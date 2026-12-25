//! When a piece of JSX is on screen: the conditions around it and the returns before it.
use super::states::States;
use oxc_ast::AstKind;
use oxc_ast::ast::{Expression, Statement};
use oxc_semantic::{NodeId, SymbolId};
use oxc_span::{GetSpan, Span};
use oxc_syntax::operator::LogicalOperator;
use std::collections::BTreeSet;

#[derive(Clone)]
pub struct Condition {
    text: String,
    holds: bool,
    pub reads: BTreeSet<SymbolId>,
    /// Where the variables it reads are declared: names taken from one value change together.
    from: BTreeSet<NodeId>,
}

pub struct Shown {
    pub when: Vec<Condition>,
    /// Where the outermost `return` around it starts.
    pub returned: Option<u32>,
    /// It is held in a variable, a table or a property on the way, so what shows it is not known.
    pub aside: bool,
}

/// The JSX is a value that something else decides about, not a part of what the component returns.
fn is_kept_aside(above: AstKind) -> bool {
    matches!(
        above,
        AstKind::VariableDeclarator(_)
            | AstKind::AssignmentExpression(_)
            | AstKind::ObjectExpression(_)
            | AstKind::ArrayExpression(_)
            | AstKind::JSXAttribute(_)
            | AstKind::CallExpression(_)
    )
}

impl Condition {
    fn of(states: &States, text: &str, holds: bool, read: Span) -> Condition {
        let reads = states.reads(read);
        let scoping = states.nodes.semantic.scoping();
        let variables = reads
            .iter()
            .filter(|symbol| states.nodes.declarator(**symbol).is_some());
        let from = variables.map(|symbol| scoping.symbol_declaration(*symbol)).collect();
        Condition {
            text: text.to_string(),
            holds,
            reads,
            from,
        }
    }

    fn is_apart(&self, other: &Condition) -> bool {
        self.reads.is_disjoint(&other.reads) && self.from.is_disjoint(&other.from)
    }
}

/// A condition on the way to the node, and whether it has to hold.
fn condition<'a>(above: AstKind<'a>, span: Span) -> Option<(&'a Expression<'a>, bool)> {
    match above {
        AstKind::LogicalExpression(logical) if logical.right.span().contains_inclusive(span) => {
            Some((&logical.left, logical.operator == LogicalOperator::And))
        }
        AstKind::ConditionalExpression(choice) if !choice.test.span().contains_inclusive(span) => {
            Some((&choice.test, choice.consequent.span().contains_inclusive(span)))
        }
        AstKind::IfStatement(branch) if !branch.test.span().contains_inclusive(span) => {
            Some((&branch.test, branch.consequent.span().contains_inclusive(span)))
        }
        _ => None,
    }
}

pub fn returns(statement: &Statement) -> bool {
    match statement {
        Statement::ReturnStatement(_) | Statement::ThrowStatement(_) => true,
        Statement::BlockStatement(block) => block.body.iter().any(returns),
        Statement::IfStatement(branch) => returns(&branch.consequent) || branch.alternate.as_ref().is_some_and(returns),
        _ => false,
    }
}

impl Shown {
    /// What has to hold for a node inside the component's `body` to be rendered.
    pub fn of<'b>(states: &States<'_, 'b>, id: NodeId, body: Span, statements: &'b [Statement<'b>]) -> Shown {
        let nodes = states.nodes.semantic.nodes();
        let text = states.nodes.semantic.source_text();
        let span = nodes.kind(id).span();
        let entry =
            |test: &Expression, holds: bool| Condition::of(states, test.span().source_text(text), holds, test.span());
        let mut shown = Shown {
            when: Vec::new(),
            returned: None,
            aside: false,
        };
        for above in nodes
            .ancestors(id)
            .take_while(|above| body.contains_inclusive(above.kind().span()))
        {
            if let AstKind::ReturnStatement(found) = above.kind() {
                shown.returned = Some(found.span.start);
            }
            shown.aside |= is_kept_aside(above.kind());
            if let AstKind::SwitchCase(case) = above.kind()
                && let AstKind::SwitchStatement(switch) = nodes.parent_kind(above.id())
            {
                let start = case
                    .test
                    .as_ref()
                    .map_or(case.span.start, |test| test.span().start)
                    .to_string();
                shown
                    .when
                    .push(Condition::of(states, &start, true, switch.discriminant.span()));
            }
            shown
                .when
                .extend(condition(above.kind(), span).map(|(test, holds)| entry(test, holds)));
        }
        for statement in statements
            .iter()
            .take_while(|statement| statement.span().end <= span.start)
        {
            if let Statement::IfStatement(branch) = statement
                && returns(&branch.consequent)
            {
                shown.when.push(entry(&branch.test, false));
            }
        }
        shown
    }

    /// Nothing that decides about the one says anything else about the other.
    pub fn is_beside(&self, other: &Shown) -> bool {
        let same = |one: &Condition| {
            other
                .when
                .iter()
                .any(|two| two.holds == one.holds && two.text == one.text)
        };
        let apart = |one: &Condition| other.when.iter().all(|two| one.is_apart(two));
        self.returned.is_some()
            && self.returned == other.returned
            && self.when.iter().all(|one| same(one) || apart(one))
    }
}
