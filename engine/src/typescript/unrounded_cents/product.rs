use super::value::Values;
use oxc_ast::AstKind;
use oxc_ast::ast::{AssignmentTarget, Expression};
use oxc_semantic::NodeId;
use oxc_span::{GetSpan, Span};
use oxc_syntax::operator::{AssignmentOperator, BinaryOperator};

use crate::typescript::support::nodes::Nodes;

pub struct Product<'b> {
    pub id: NodeId,
    pub span: Span,
    pub factors: Vec<&'b Expression<'b>>,
    pub in_place: Option<&'b AssignmentTarget<'b>>,
}

fn factors<'b>(expression: &'b Expression<'b>, into: &mut Vec<&'b Expression<'b>>) {
    match expression.without_parentheses() {
        Expression::BinaryExpression(binary) if binary.operator == BinaryOperator::Multiplication => {
            factors(&binary.left, into);
            factors(&binary.right, into);
        }
        _ => into.push(expression),
    }
}

fn without_hundred<'b>(values: &Values<'_, 'b>, mut all: Vec<&'b Expression<'b>>) -> Option<Vec<&'b Expression<'b>>> {
    let at = all.iter().position(|factor| values.is_hundred(factor))?;
    all.remove(at);
    Some(all)
}

fn is_inner(nodes: &Nodes, id: NodeId) -> bool {
    let (_, above) = nodes.above(id);
    matches!(above, AstKind::BinaryExpression(binary) if binary.operator == BinaryOperator::Multiplication)
}

pub fn may_have(nodes: &Nodes) -> bool {
    let hundred_or_name = |side: &Expression| match side.without_parentheses() {
        Expression::NumericLiteral(number) => number.value == 100.0,
        Expression::Identifier(_) => true,
        _ => false,
    };
    nodes.semantic.nodes().iter().any(|node| match node.kind() {
        AstKind::BinaryExpression(binary) if binary.operator == BinaryOperator::Multiplication => {
            hundred_or_name(&binary.left) || hundred_or_name(&binary.right)
        }
        AstKind::AssignmentExpression(assignment) => assignment.operator == AssignmentOperator::Multiplication,
        _ => false,
    })
}

pub fn all<'b>(nodes: &Nodes<'b>, values: &Values<'_, 'b>) -> Vec<Product<'b>> {
    let mut found = Vec::new();
    for node in nodes.semantic.nodes().iter() {
        let (id, span) = (node.id(), node.kind().span());
        match node.kind() {
            AstKind::BinaryExpression(binary)
                if binary.operator == BinaryOperator::Multiplication && !is_inner(nodes, id) =>
            {
                let mut both = Vec::new();
                factors(&binary.left, &mut both);
                factors(&binary.right, &mut both);
                if let Some(factors) = without_hundred(values, both) {
                    found.push(Product {
                        id,
                        span,
                        factors,
                        in_place: None,
                    });
                }
            }
            AstKind::AssignmentExpression(assignment)
                if assignment.operator == AssignmentOperator::Multiplication
                    && values.is_hundred(&assignment.right) =>
            {
                found.push(Product {
                    id,
                    span,
                    factors: Vec::new(),
                    in_place: Some(&assignment.left),
                });
            }
            _ => {}
        }
    }
    found
}
