//! The columns that a statement picks its records by, and what it compares them with.
use super::super::names::{is_counter, is_id, is_secret};
use super::given::Given;
use super::{Code, called};
use oxc_ast::ast::{CallExpression, Expression, ObjectExpression, ObjectPropertyKind, PropertyKey};
use oxc_span::{GetSpan, Span};

pub fn argument<'b>(call: &'b CallExpression<'b>, at: usize) -> Option<&'b Expression<'b>> {
    call.arguments
        .get(at)?
        .as_expression()
        .map(Expression::get_inner_expression)
}

fn key(key: &PropertyKey) -> String {
    match key {
        PropertyKey::StaticIdentifier(name) => name.name.to_string(),
        PropertyKey::StringLiteral(text) => text.value.as_str().unwrap_or_default().to_string(),
        _ => String::new(),
    }
}

/// An object written in place, or in the variable that is named.
fn object<'b>(code: &Code<'b>, value: &'b Expression<'b>) -> Option<&'b ObjectExpression<'b>> {
    match value.get_inner_expression() {
        Expression::ObjectExpression(object) => Some(object),
        Expression::Identifier(name) => match code.initializer(name)?.get_inner_expression() {
            Expression::ObjectExpression(object) => Some(object),
            _ => None,
        },
        _ => None,
    }
}

pub fn member<'b>(code: &Code<'b>, value: &'b Expression<'b>, name: &str) -> Option<&'b Expression<'b>> {
    object(code, value)?.properties.iter().find_map(|each| match each {
        ObjectPropertyKind::ObjectProperty(property) if key(&property.key) == name => Some(&property.value),
        _ => None,
    })
}

/// The columns a filter compares, and what with.
pub fn compared<'b>(
    code: &Code<'b>,
    value: &'b Expression<'b>,
    name: &str,
    found: &mut Vec<(String, Span)>,
    depth: usize,
) {
    let value = value.get_inner_expression();
    let nested = object(code, value).filter(|_| depth < 6);
    if let Some(nested) = nested {
        for property in &nested.properties {
            if let ObjectPropertyKind::ObjectProperty(property) = property {
                let own = key(&property.key);
                let operator = own.starts_with('$') || matches!(own.as_str(), "in" | "equals" | "AND" | "OR");
                let below = if operator { name } else { own.as_str() };
                compared(code, &property.value, below, found, depth + 1);
            }
        }
        return;
    }
    match value {
        Expression::ArrayExpression(list) if name.is_empty() => {
            for each in list.elements.iter().filter_map(|each| each.as_expression()) {
                compared(code, each, name, found, depth + 1);
            }
        }
        Expression::CallExpression(call) => match called(&call.callee) {
            Some("and" | "or") if depth < 6 => {
                for each in call.arguments.iter().filter_map(|each| each.as_expression()) {
                    compared(code, each, name, found, depth + 1);
                }
            }
            Some("eq" | "inArray") if call.arguments.len() == 2 => {
                let column = argument(call, 0).and_then(called).unwrap_or_default();
                found.extend(argument(call, 1).map(|value| (column.to_string(), value.span())));
            }
            _ => found.push((name.to_string(), value.span())),
        },
        _ => found.push((name.to_string(), value.span())),
    }
}

/// `{ increment: 1 }`, `post.views + 1` or `` sql`${posts.views} + 1` ``, or a date for `lastSeenAt`.
fn is_step<'b>(code: &Code<'b>, name: &str, value: &'b Expression<'b>) -> bool {
    match value.get_inner_expression() {
        Expression::ObjectExpression(_) => ["increment", "decrement"]
            .iter()
            .any(|step| member(code, value, step).is_some()),
        Expression::BinaryExpression(_) | Expression::TaggedTemplateExpression(_) => true,
        Expression::NewExpression(_) | Expression::CallExpression(_) => name.starts_with("last"),
        _ => false,
    }
}

/// The change only moves counters, as a page view does.
pub fn only_counts<'b>(code: &Code<'b>, payload: Option<&'b Expression<'b>>) -> bool {
    let Some(payload) = payload.and_then(|payload| object(code, payload)) else {
        return false;
    };
    let mut each = payload.properties.iter().map(|each| match each {
        ObjectPropertyKind::ObjectProperty(property) => {
            let name = key(&property.key);
            name == "updatedAt"
                || name == "$inc" && only_named_counters(code, &property.value)
                || is_counter(&name) && is_step(code, &name, &property.value)
        }
        ObjectPropertyKind::SpreadProperty(_) => false,
    });
    !payload.properties.is_empty() && each.all(|counts| counts)
}

fn only_named_counters<'b>(code: &Code<'b>, value: &'b Expression<'b>) -> bool {
    object(code, value).is_some_and(|object| {
        object
            .properties
            .iter()
            .all(|each| matches!(each, ObjectPropertyKind::ObjectProperty(property) if is_counter(&key(&property.key))))
    })
}

pub fn picked(given: &Given, filters: &[(String, Span)]) -> bool {
    let secret = filters
        .iter()
        .any(|(name, _)| is_secret(name) || name.to_ascii_lowercase().ends_with("code"));
    !secret && filters.iter().any(|(name, value)| is_id(name) && given.is_in(*value))
}
