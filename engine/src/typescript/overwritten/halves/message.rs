//! What a finding says: what is lost, when, and the one value that keeps both.
use super::spreads::{Half, Setter};
use super::terms::Term;
use crate::typescript::overwritten::inputs::Inputs;
use oxc_ast::ast::{BinaryOperator, Expression, LogicalOperator, UnaryOperator};
use oxc_span::GetSpan;

/// Keys whose two values are two places in one order, which no single object may express.
const ORDERS: [&str; 3] = ["orderBy", "sort", "order"];

fn flat(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A condition as it is written, or its opposite where the value is added when the test fails.
fn written(inputs: &Inputs, condition: &Expression, positive: bool) -> String {
    let inner = condition.get_inner_expression();
    let text = |expression: &Expression| flat(inputs.nodes.text(expression.span()));
    if positive {
        let loose = match inner {
            Expression::ConditionalExpression(_) => true,
            Expression::LogicalExpression(logical) => logical.operator != LogicalOperator::And,
            _ => false,
        };
        return if loose {
            format!("({})", text(inner))
        } else {
            text(condition)
        };
    }
    match inner {
        Expression::UnaryExpression(not) if not.operator == UnaryOperator::LogicalNot => text(&not.argument),
        Expression::BinaryExpression(comparison) => {
            let opposite = match comparison.operator {
                BinaryOperator::StrictEquality => "!==",
                BinaryOperator::Equality => "!=",
                BinaryOperator::StrictInequality => "===",
                BinaryOperator::Inequality => "==",
                _ => return format!("!({})", text(inner)),
            };
            format!("{} {opposite} {}", text(&comparison.left), text(&comparison.right))
        }
        Expression::Identifier(_) | Expression::StaticMemberExpression(_) => {
            format!("!{}", text(inner))
        }
        _ => format!("!({})", text(inner)),
    }
}

fn condition(inputs: &Inputs, setter: &Setter) -> String {
    let parts = setter
        .conditions
        .iter()
        .map(|(condition, positive)| written(inputs, condition, *positive));
    parts.collect::<Vec<_>>().join(" && ")
}

pub fn of(inputs: &Inputs, first: &Setter, second: &Setter, asked: [&Term; 2]) -> String {
    let (key, from, to) = (
        first.written_key.trim_matches(['\'', '"']),
        &asked[0].shown,
        &asked[1].shown,
    );
    let when = format!("when both `{from}` and `{to}` are given");
    match (&first.half, &second.half) {
        (
            Half::Operator {
                name: lost,
                written: one,
                ..
            },
            Half::Operator {
                name: kept,
                written: other,
                ..
            },
        ) => {
            let (a, b) = (condition(inputs, first), condition(inputs, second));
            if ORDERS.contains(&key) {
                return format!(
                    "`{key}` keeps only its last value, so `{lost}` is lost {when} and only `{kept}` counts. Put both \
                     into one list, in the order that counts."
                );
            }
            let (one, other) = (flat(one), flat(other));
            let fix = format!(
                "...(({a} || {b}) && {{ {}: {{ ...({a} && {{ {one} }}), ...({b} && {{ {other} }}) }} }})",
                first.written_key,
            );
            format!(
                "`{key}` keeps only its last value, so `{lost}` is lost {when} and only `{kept}` counts. Put both into \
                 one value: `{fix}`."
            )
        }
        _ => {
            let list = match key {
                "AND" | "OR" => "AND",
                "$nor" => "$nor",
                _ => "$and",
            };
            format!(
                "`{key}` keeps only its last value, so the first list is lost {when} and only the second counts. Put \
                 both into one `{list}` list, so that both count."
            )
        }
    }
}
