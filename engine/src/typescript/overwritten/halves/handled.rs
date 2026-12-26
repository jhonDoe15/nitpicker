//! Whether the code around an object shows that both inputs are not given, or that this case is taken care of.
use super::terms::{Kind, Term};
use crate::typescript::overwritten::inputs::{Inputs, Part, Path};
use oxc_ast::AstKind;
use oxc_ast::ast::UnaryOperator;
use oxc_ast::ast::{Argument, BinaryOperator, Expression, LogicalOperator, ObjectExpression, Statement};
use oxc_ast::ast::{TSSignature, TSType};
use oxc_semantic::NodeId;
use oxc_span::{GetSpan, Span};

fn exits(statement: &Statement) -> bool {
    match statement {
        Statement::ReturnStatement(_) | Statement::ThrowStatement(_) => true,
        Statement::ContinueStatement(_) | Statement::BreakStatement(_) => true,
        Statement::BlockStatement(block) => block.body.last().is_some_and(exits),
        _ => false,
    }
}

/// The member of a written object type that the name has, typed `never`.
fn never(member: &TSType, name: &str) -> bool {
    let TSType::TSTypeLiteral(literal) = member else {
        return false;
    };
    literal.members.iter().any(|signature| {
        let TSSignature::TSPropertySignature(property) = signature else {
            return false;
        };
        let named = property.key.static_name().is_some_and(|key| key == name);
        let annotated = property
            .type_annotation
            .as_ref()
            .map(|annotation| &annotation.type_annotation);
        named && matches!(annotated, Some(TSType::TSNeverKeyword(_)))
    })
}

fn within(inner: Span, outer: Span) -> bool {
    outer.start <= inner.start && inner.end <= outer.end
}

struct Guards<'i, 'a, 'b> {
    inputs: &'i Inputs<'a, 'b>,
    both: [&'i Path; 2],
}

impl<'b> Guards<'_, '_, 'b> {
    fn terms(&self, test: &Expression<'b>, positive: bool) -> Vec<Term> {
        let mut terms = Vec::new();
        self.inputs.terms(test, positive, &mut terms);
        terms
    }

    /// The test asks for one or both of the inputs and for nothing else.
    fn only_asks(&self, test: &Expression<'b>) -> bool {
        let terms = self.terms(test, true);
        terms
            .iter()
            .all(|term| matches!(&term.kind, Kind::Has(path) if self.both.contains(&path)))
    }

    fn denied(&self, test: &Expression<'b>, positive: bool) -> bool {
        let terms = self.terms(test, positive);
        terms
            .iter()
            .any(|term| matches!(&term.kind, Kind::Lacks(path) if self.both.contains(&path)))
    }

    fn earlier(&self, statements: &[Statement<'b>], at: Span) -> bool {
        statements
            .iter()
            .take_while(|statement| statement.span().end <= at.start)
            .any(|statement| match statement {
                Statement::IfStatement(branch) => {
                    exits(&branch.consequent)
                        && (self.only_asks(&branch.test) || self.compares_both(&branch.test, true))
                }
                Statement::ExpressionStatement(written) => self.asserted(&written.expression),
                _ => false,
            })
    }

    /// Which input a yes-or-no question such as `!!a`, `!a` or `a == null` is about, and whether yes means given.
    fn presence(&self, side: &Expression<'b>) -> Option<(usize, bool)> {
        let asked = match side.get_inner_expression() {
            Expression::UnaryExpression(not) => not.operator == UnaryOperator::LogicalNot,
            Expression::CallExpression(call) => self.inputs.nodes.text(call.callee.span()) == "Boolean",
            Expression::BinaryExpression(comparison) => {
                let missing = self.inputs.nodes.text(comparison.right.span());
                comparison.operator.is_equality() && matches!(missing, "undefined" | "null")
            }
            _ => false,
        };
        let terms = self.terms(side, true);
        let [term] = terms.as_slice() else { return None };
        let (path, given) = match &term.kind {
            Kind::Has(path) => (path, true),
            Kind::Lacks(path) => (path, false),
            Kind::Other { .. } => return None,
        };
        let input = self.both.iter().position(|input| *input == path)?;
        asked.then_some((input, given))
    }

    /// `if (!!a === !!b) throw` leaves only the cases where exactly one is given.
    fn compares_both(&self, test: &Expression<'b>, equal: bool) -> bool {
        let Expression::BinaryExpression(comparison) = test.get_inner_expression() else {
            return false;
        };
        if !comparison.operator.is_equality() {
            return false;
        }
        let written_equal = matches!(
            comparison.operator,
            BinaryOperator::Equality | BinaryOperator::StrictEquality
        );
        let (Some(first), Some(second)) = (self.presence(&comparison.left), self.presence(&comparison.right)) else {
            return false;
        };
        first.0 != second.0 && (written_equal == (first.1 == second.1)) == equal
    }

    /// `invariant(!(a && b))` and `assert(..)` throw when both are given.
    fn asserted(&self, expression: &Expression<'b>) -> bool {
        let Expression::CallExpression(call) = expression.get_inner_expression() else {
            return false;
        };
        let callee = self.inputs.nodes.text(call.callee.span());
        if !matches!(callee, "invariant" | "assert" | "assert.ok") {
            return false;
        }
        let Some(test) = call.arguments.first().and_then(Argument::as_expression) else {
            return false;
        };
        let failing = self.terms(test, false);
        let asks = |term: &Term| matches!(&term.kind, Kind::Has(path) if self.both.contains(&path));
        failing.iter().all(asks) || self.compares_both(test, false)
    }

    /// A type written in the file, `{ from: Date; to?: never } | { to: Date; from?: never }`, allows only one.
    fn one_of_a_union(&self) -> bool {
        let scoping = self.inputs.nodes.semantic.scoping();
        let [first, second] = self.both.map(|path| match path.last() {
            Some(Part::Name(name)) => name.as_str(),
            Some(Part::Variable(symbol)) => scoping.symbol_name(*symbol),
            None => "",
        });
        self.inputs.nodes.semantic.nodes().iter().any(|node| {
            let AstKind::TSUnionType(union) = node.kind() else {
                return false;
            };
            let refused: Vec<[bool; 2]> = union
                .types
                .iter()
                .map(|member| [never(member, first), never(member, second)])
                .collect();
            refused.iter().all(|[a, b]| a != b) && [0, 1].iter().all(|side| refused.iter().any(|each| each[*side]))
        })
    }

    fn around(&self, above: AstKind<'b>, at: Span) -> bool {
        match above {
            AstKind::IfStatement(branch) => {
                if within(at, branch.consequent.span()) {
                    return self.denied(&branch.test, true);
                }
                let other = branch.alternate.as_ref().is_some_and(|other| within(at, other.span()));
                other && (self.denied(&branch.test, false) || self.only_asks(&branch.test))
            }
            AstKind::ConditionalExpression(choice) => {
                if within(at, choice.consequent.span()) {
                    return self.denied(&choice.test, true);
                }
                let other = within(at, choice.alternate.span());
                other && (self.denied(&choice.test, false) || self.only_asks(&choice.test))
            }
            AstKind::LogicalExpression(logical) if logical.operator == LogicalOperator::And => {
                within(at, logical.right.span()) && self.denied(&logical.left, true)
            }
            AstKind::BlockStatement(block) => self.earlier(&block.body, at),
            AstKind::FunctionBody(body) => self.earlier(&body.statements, at),
            AstKind::Program(program) => self.earlier(&program.body, at),
            AstKind::SwitchCase(case) => self.earlier(&case.consequent, at),
            _ => false,
        }
    }
}

/// The key is assigned on the variable that holds the object, after the object was made.
fn set_later(inputs: Inputs, id: NodeId, end: u32, key: &str) -> bool {
    let nodes = inputs.nodes.semantic.nodes();
    let held = nodes.ancestor_ids(id).find_map(|above| match nodes.kind(above) {
        AstKind::VariableDeclarator(declarator) => declarator.id.get_binding_identifier()?.symbol_id.get(),
        _ => None,
    });
    let Some(symbol) = held else { return false };
    inputs.nodes.uses(symbol).any(|used| {
        let written = nodes.ancestor_ids(used).find_map(|above| match nodes.kind(above) {
            AstKind::AssignmentExpression(assignment) => Some(assignment),
            _ => None,
        });
        written.is_some_and(|assignment| {
            let target = inputs.nodes.text(assignment.left.span());
            assignment.span.start > end && target.split(['.', '[', '\'', '"', ']']).any(|part| part == key)
        })
    })
}

pub fn handled(inputs: Inputs, id: NodeId, object: &ObjectExpression, key: &str, both: [&Path; 2]) -> bool {
    let nodes = inputs.nodes.semantic.nodes();
    let guards = Guards { inputs: &inputs, both };
    let guarded = nodes
        .ancestor_ids(id)
        .any(|above| guards.around(nodes.kind(above), object.span));
    guarded || guards.one_of_a_union() || set_later(inputs, id, object.span.end, key)
}
