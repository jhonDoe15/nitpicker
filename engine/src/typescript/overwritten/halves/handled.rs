//! Whether the code around an object shows that both inputs are not given, or that this case is taken care of.
use super::terms::{Kind, Term};
use crate::typescript::overwritten::inputs::{Inputs, Path};
use oxc_ast::AstKind;
use oxc_ast::ast::{Expression, LogicalOperator, ObjectExpression, Statement};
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
        terms.iter().all(|term| matches!(&term.kind, Kind::Has(path) if self.both.contains(&path)))
    }

    fn denied(&self, test: &Expression<'b>, positive: bool) -> bool {
        let terms = self.terms(test, positive);
        terms.iter().any(|term| matches!(&term.kind, Kind::Lacks(path) if self.both.contains(&path)))
    }

    fn earlier(&self, statements: &[Statement<'b>], at: Span) -> bool {
        statements.iter().take_while(|statement| statement.span().end <= at.start).any(|statement| {
            let Statement::IfStatement(branch) = statement else {
                return false;
            };
            exits(&branch.consequent) && self.only_asks(&branch.test)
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
fn set_later(inputs: &Inputs, id: NodeId, end: u32, key: &str) -> bool {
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

pub fn handled(inputs: &Inputs, id: NodeId, object: &ObjectExpression, key: &str, both: [&Path; 2]) -> bool {
    let nodes = inputs.nodes.semantic.nodes();
    let guards = Guards { inputs, both };
    let guarded = nodes.ancestor_ids(id).any(|above| guards.around(nodes.kind(above), object.span));
    guarded || set_later(inputs, id, object.span.end, key)
}
