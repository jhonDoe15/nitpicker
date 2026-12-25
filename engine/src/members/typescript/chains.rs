//! TypeScript decisions written as `if`s or nested conditionals.
use super::super::chain::{Arm, Test, joined, runs};
use super::super::model::{Form, Switch, mentions};
use super::{Source, declared::over};
use oxc_ast::AstKind;
use oxc_ast::ast::{
    BinaryOperator, ConditionalExpression, Expression, IfStatement, LogicalOperator, Statement, UnaryOperator,
};
use oxc_semantic::NodeId;
use oxc_span::{GetSpan, Span};

struct Compared<'b, 'a> {
    test: Test,
    subject: &'b Expression<'a>,
}

/// `'open'`, or `Open` of `Status.Open` with `Status`.
fn member(value: &Expression) -> Option<(String, Option<String>)> {
    match value.get_inner_expression() {
        Expression::StringLiteral(text) => Some((text.value.as_str()?.to_string(), None)),
        Expression::StaticMemberExpression(member) => {
            let Expression::Identifier(owner) = member.object.get_inner_expression() else {
                return None;
            };
            let typed = owner.name.starts_with(char::is_uppercase);
            typed.then(|| (member.property.name.to_string(), Some(owner.name.to_string())))
        }
        _ => None,
    }
}

fn absent(value: &Expression) -> bool {
    match value.get_inner_expression() {
        Expression::NullLiteral(_) => true,
        Expression::Identifier(name) => name.name == "undefined",
        _ => false,
    }
}

impl<'a> Source<'_, 'a> {
    fn pair<'b>(&self, left: &'b Expression<'a>, right: &'b Expression<'a>) -> Option<Compared<'b, 'a>> {
        for (subject, other) in [(left, right), (right, left)] {
            let written = || self.text(subject.span());
            if absent(other) {
                return Some(Compared {
                    test: Test::absent(written()),
                    subject,
                });
            }
            if let Some((name, owner)) = member(other).filter(|_| member(subject).is_none()) {
                return Some(Compared {
                    test: Test {
                        subject: written(),
                        named: vec![name],
                        owner,
                    },
                    subject,
                });
            }
        }
        None
    }

    fn compared<'b>(&self, condition: &'b Expression<'a>) -> Option<Compared<'b, 'a>> {
        match condition.without_parentheses() {
            Expression::BinaryExpression(binary) => match binary.operator {
                BinaryOperator::StrictEquality | BinaryOperator::Equality => self.pair(&binary.left, &binary.right),
                _ => None,
            },
            Expression::UnaryExpression(not) if not.operator == UnaryOperator::LogicalNot => {
                let subject = not.argument.without_parentheses();
                matches!(
                    subject,
                    Expression::Identifier(_) | Expression::StaticMemberExpression(_)
                )
                .then(|| Compared {
                    test: Test::absent(self.text(subject.span())),
                    subject,
                })
            }
            Expression::LogicalExpression(either) if either.operator == LogicalOperator::Or => {
                let (first, second) = (self.compared(&either.left)?, self.compared(&either.right)?);
                Some(Compared {
                    test: first.test.or(second.test)?,
                    subject: first.subject,
                })
            }
            _ => None,
        }
    }

    fn line_and_column(&self, span: Span) -> (usize, usize) {
        let lines = &self.parsed.lines;
        (
            lines.line(span.start) as usize,
            lines.column_utf16(self.parsed.text, span.start) as usize + 1,
        )
    }

    fn around(&self, id: NodeId) -> String {
        let nodes = self.semantic.nodes();
        let around = nodes.ancestors(id).map(|above| above.kind()).find(|above| {
            matches!(
                above,
                AstKind::Function(_) | AstKind::ArrowFunctionExpression(_) | AstKind::Program(_)
            )
        });
        around.map(|above| self.text(above.span())).unwrap_or_default()
    }

    /// Whether an `if` or a conditional around the node already looks at the value.
    fn narrowed(&self, id: NodeId, subject: &str) -> bool {
        let nodes = self.semantic.nodes();
        for above in nodes.ancestors(id).map(|above| above.kind()) {
            let condition = match above {
                AstKind::IfStatement(outer) => outer.test.span(),
                AstKind::ConditionalExpression(outer) => outer.test.span(),
                AstKind::Function(_) | AstKind::ArrowFunctionExpression(_) => return false,
                _ => continue,
            };
            if mentions(&self.text(condition), subject) {
                return true;
            }
        }
        false
    }

    fn found(&self, test: Test, subject: &Expression<'a>, at: Span, form: Form) -> Switch {
        let (line, column) = self.line_and_column(at);
        Switch {
            form,
            file: self.file.to_string(),
            line,
            column,
            over: over(self.semantic, subject, 0),
            value: test.subject,
            named: test.named,
            owner: test.owner,
            ..Switch::default()
        }
    }
}

struct Chain<'b, 'a> {
    test: Option<Test>,
    subject: Option<&'b Expression<'a>>,
    arms: usize,
    leaves: bool,
    otherwise: Option<&'b Statement<'a>>,
    conditions: String,
}

/// The last statement of the branch leaves.
fn leaves(statement: &Statement) -> bool {
    match statement {
        Statement::ReturnStatement(_) | Statement::ThrowStatement(_) | Statement::ContinueStatement(_) => true,
        Statement::BlockStatement(block) => block.body.last().is_some_and(leaves),
        _ => false,
    }
}

fn chain<'b, 'a>(source: &Source<'_, 'a>, first: &'b IfStatement<'a>) -> Chain<'b, 'a> {
    let (mut tests, mut subject, mut conditions) = (Vec::new(), None, Vec::new());
    let (mut current, mut all_leave, mut otherwise) = (Some(first), true, None);
    while let Some(node) = current.take() {
        conditions.push(source.text(node.test.span()));
        let found = source.compared(&node.test);
        subject = subject.or(found.as_ref().map(|found| found.subject));
        tests.push(found.map(|found| found.test));
        all_leave &= leaves(&node.consequent);
        match &node.alternate {
            Some(Statement::IfStatement(next)) => current = Some(next),
            other => otherwise = other.as_ref(),
        }
    }
    let arms = tests.len();
    let leaves = all_leave && otherwise.is_none();
    Chain {
        test: joined(tests),
        subject,
        arms,
        leaves,
        otherwise,
        conditions: conditions.join(" "),
    }
}

/// The decisions in one list of statements.
fn statements<'a>(source: &Source<'_, 'a>, id: NodeId, list: &[Statement<'a>], found: &mut Vec<Switch>) {
    let chains: Vec<Option<Chain>> = list
        .iter()
        .map(|statement| match statement {
            Statement::IfStatement(first) => Some(chain(source, first)),
            _ => None,
        })
        .collect();
    let around = source.around(id);
    for (at, chain) in chains.iter().enumerate() {
        let Some(chain) = chain.as_ref().filter(|chain| !chain.leaves) else {
            continue;
        };
        let (Some(test), Some(subject)) = (chain.test.clone(), chain.subject) else {
            continue;
        };
        if chain.otherwise.is_none() && chain.arms < 2 || source.narrowed(id, &test.subject) {
            continue;
        }
        let (span, form) = match chain.otherwise {
            Some(otherwise) => (otherwise.span(), Form::LastBranch),
            None => (list[at].span(), Form::NoBranch),
        };
        let mut one = source.found(test, subject, span, form);
        one.fallback = chain
            .otherwise
            .map(|otherwise| source.text(otherwise.span()))
            .unwrap_or_default();
        one.after = list
            .get(at + 1)
            .map(|next| source.text(next.span()))
            .unwrap_or_default();
        one.around.clone_from(&around);
        found.push(one);
    }
    let arms: Vec<Option<Arm>> = chains
        .iter()
        .map(|chain| {
            chain.as_ref().map(|chain| Arm {
                test: chain.test.clone(),
                leaves: chain.leaves,
                conditions: chain.conditions.clone(),
            })
        })
        .collect();
    for (first, end, test) in runs(&arms) {
        let Some(subject) = chains[first].as_ref().and_then(|chain| chain.subject) else {
            continue;
        };
        if source.narrowed(id, &test.subject) {
            continue;
        }
        let (span, form) = match list.get(end) {
            Some(next) => (next.span(), Form::LastBranch),
            None => (list[first].span(), Form::NoBranch),
        };
        let mut one = source.found(test, subject, span, form);
        let rest = list[end..].iter().map(|statement| source.text(statement.span()));
        one.fallback = rest.collect::<Vec<_>>().join(" ");
        one.around.clone_from(&around);
        found.push(one);
    }
}

fn conditional<'a>(source: &Source<'_, 'a>, id: NodeId, first: &ConditionalExpression<'a>) -> Option<Switch> {
    let nested = matches!(
        source.semantic.nodes().parent_kind(id),
        AstKind::ConditionalExpression(parent) if parent.alternate.span() == first.span
    );
    if nested {
        return None;
    }
    let (mut tests, mut subject, mut current) = (Vec::new(), None, first);
    let last = loop {
        let compared = source.compared(&current.test);
        subject = subject.or(compared.as_ref().map(|compared| compared.subject));
        tests.push(compared.map(|compared| compared.test));
        match current.alternate.without_parentheses() {
            Expression::ConditionalExpression(next) => current = next,
            last => break last,
        }
    };
    let test = joined(tests)?;
    if source.narrowed(id, &test.subject) {
        return None;
    }
    let mut one = source.found(test, subject?, last.span(), Form::LastBranch);
    one.fallback = source.text(last.span());
    one.around = source.around(id);
    Some(one)
}

pub fn of(source: &Source) -> Vec<Switch> {
    let mut found = Vec::new();
    for node in source.semantic.nodes().iter() {
        match node.kind() {
            AstKind::Program(program) => statements(source, node.id(), &program.body, &mut found),
            AstKind::FunctionBody(body) => statements(source, node.id(), &body.statements, &mut found),
            AstKind::BlockStatement(block) => statements(source, node.id(), &block.body, &mut found),
            AstKind::SwitchCase(case) => statements(source, node.id(), &case.consequent, &mut found),
            AstKind::ConditionalExpression(first) => found.extend(conditional(source, node.id(), first)),
            _ => {}
        }
    }
    found
}
