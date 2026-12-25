use crate::typescript::support::nodes::Nodes;
use oxc_ast::AstKind;
use oxc_ast::ast::{Expression, ObjectExpression, ObjectPropertyKind, PropertyKey};
use oxc_syntax::operator::{BinaryOperator, LogicalOperator};
use std::collections::HashSet;

fn is_zero(expression: &Expression) -> bool {
    matches!(expression.without_parentheses(), Expression::NumericLiteral(found) if found.value == 0.0)
}

fn is_of_a_local_value(nodes: &Nodes, expression: &Expression) -> bool {
    let (name, member) = match expression {
        Expression::Identifier(name) => (name, false),
        Expression::StaticMemberExpression(found) => match &found.object {
            Expression::Identifier(owner) => (owner, true),
            _ => return false,
        },
        _ => return false,
    };
    let declarator = nodes.symbol(name).and_then(|symbol| nodes.declarator(symbol));
    declarator
        .and_then(|found| found.init.as_ref())
        .is_some_and(|init| match init {
            Expression::ObjectExpression(_) => member,
            Expression::NumericLiteral(_) => !member,
            _ => false,
        })
}

fn name_of<'b>(nodes: &Nodes<'b>, expression: &'b Expression<'b>) -> Option<&'b str> {
    let expression = expression.get_inner_expression();
    if is_of_a_local_value(nodes, expression) {
        return None;
    }
    match expression {
        Expression::Identifier(name) => Some(name.name.as_str()),
        Expression::StaticMemberExpression(member) => Some(member.property.name.as_str()),
        Expression::ChainExpression(chain) => match &chain.expression {
            oxc_ast::ast::ChainElement::StaticMemberExpression(member) => Some(member.property.name.as_str()),
            _ => None,
        },
        _ => None,
    }
}

fn passed<'b>(object: &'b ObjectExpression<'b>, found: &mut HashSet<&'b str>) {
    for property in &object.properties {
        if let ObjectPropertyKind::ObjectProperty(property) = property
            && is_zero(&property.value)
            && let PropertyKey::StaticIdentifier(name) = &property.key
        {
            found.insert(name.name.as_str());
        }
    }
}

pub fn zeros<'b>(nodes: &Nodes<'b>) -> HashSet<&'b str> {
    let mut found = HashSet::new();
    for node in nodes.semantic.nodes().iter() {
        match node.kind() {
            AstKind::BinaryExpression(binary) => {
                let equal = binary.operator.is_equality();
                let bounds = matches!(
                    binary.operator,
                    BinaryOperator::GreaterEqualThan | BinaryOperator::LessThan
                );
                if (equal || bounds) && is_zero(&binary.right) {
                    found.extend(name_of(nodes, &binary.left));
                }
                if equal && is_zero(&binary.left) {
                    found.extend(name_of(nodes, &binary.right));
                }
            }
            AstKind::LogicalExpression(logical) if logical.operator == LogicalOperator::Coalesce => {
                if is_zero(&logical.right) {
                    found.extend(name_of(nodes, &logical.left));
                }
            }
            AstKind::AssignmentPattern(pattern) if is_zero(&pattern.right) => {
                found.extend(pattern.left.get_binding_identifier().map(|name| name.name.as_str()));
            }
            AstKind::FormalParameter(parameter) => {
                if parameter.initializer.as_ref().is_some_and(|value| is_zero(value)) {
                    found.extend(
                        parameter
                            .pattern
                            .get_binding_identifier()
                            .map(|name| name.name.as_str()),
                    );
                }
            }
            AstKind::CallExpression(call) => {
                for argument in &call.arguments {
                    if let Some(Expression::ObjectExpression(object)) = argument.as_expression() {
                        passed(object, &mut found);
                    }
                }
            }
            _ => {}
        }
    }
    found
}
