//! The retry values a call hands over, and whether each of them switches retrying off.
use crate::typescript::rules::runtime::processes::timeouts::keys::property_key_name;
use crate::typescript::rules::security_values::resolve_constant;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::{Node, Value};
use crate::typescript::rules::test_checks::fixed_sleep::numbers::constant_number;

const RETRY_KEYS: [&str; 2] = ["retry", "retries"];

fn is_off<'s>(scopes: &Scopes<'_, 's>, node: Node<'s>) -> bool {
    let value = resolve_constant(scopes, Some(node));
    let literal = value.is_some_and(|value| {
        value.is_null_value() || (value.is("Literal") && value.get("value") == Value::Bool(false))
    });
    let undefined = value.is_some_and(|value| value.is("Identifier") && value.name().as_deref() == Some("undefined"));
    constant_number(scopes, Some(node)) == Some(0.0) || literal || undefined
}

fn retry_leaves<'s>(scopes: &Scopes<'_, 's>, node: Node<'s>) -> Vec<Node<'s>> {
    match resolve_constant(scopes, Some(node)).filter(|resolved| resolved.is("ObjectExpression")) {
        Some(object) => object
            .nodes("properties")
            .into_iter()
            .map(|property| {
                if property.is("Property") {
                    property.node("value").unwrap_or(property)
                } else {
                    property
                }
            })
            .collect(),
        None => vec![node],
    }
}

pub fn is_off_everywhere<'s>(scopes: &Scopes<'_, 's>, node: Node<'s>) -> bool {
    retry_leaves(scopes, node).into_iter().all(|leaf| is_off(scopes, leaf))
}

/// `retryValues`: the values of `retry` and `retries` properties of an options argument, through constants,
/// conditionals and spreads.
pub fn retry_values<'s>(scopes: &Scopes<'_, 's>, node: Option<Node<'s>>) -> Vec<Node<'s>> {
    let mut pending: Vec<Option<Node>> = vec![node];
    let mut seen: Vec<Node> = Vec::new();
    let mut values = Vec::new();
    let mut index = 0;
    while index < pending.len() {
        let current = pending[index];
        index += 1;
        let Some(resolved) = resolve_constant(scopes, current) else {
            continue;
        };
        if seen.contains(&resolved) {
            continue;
        }
        seen.push(resolved);
        let properties = if resolved.is("ObjectExpression") {
            resolved.nodes("properties")
        } else {
            Vec::new()
        };
        if resolved.is("ConditionalExpression") {
            pending.extend([resolved.node("consequent"), resolved.node("alternate")]);
        }
        pending.extend(
            properties
                .iter()
                .filter(|property| property.is("SpreadElement"))
                .map(|spread| spread.node("argument")),
        );
        for property in properties.iter().filter(|property| property.is("Property")) {
            if property_key_name(*property).is_some_and(|name| RETRY_KEYS.contains(&name.as_str())) {
                values.extend(property.node("value"));
            }
        }
    }
    values
}
