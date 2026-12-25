//! `repeats/short-lists.mts`: lists and counted loops that stay short.
use crate::typescript::rules::patterns::syntax::resolve_constant;
use crate::typescript::rules::security_values::member_name;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::{Node, Value};

const SHORT: f64 = 20.0;
const SAME_LENGTH: [&str; 7] = ["keys", "values", "entries", "fill", "map", "filter", "reverse"];
const OBJECT_LISTS: [&str; 3] = ["keys", "values", "entries"];

fn number_of<'v>(scopes: &Scopes<'_, 'v>, node: Option<Node<'v>>) -> Option<f64> {
    let value = resolve_constant(scopes, node?);
    match value.get("value") {
        Value::Number(number) if value.is("Literal") => Some(number),
        _ => None,
    }
}

fn is_short_number<'v>(scopes: &Scopes<'_, 'v>, node: Option<Node<'v>>) -> bool {
    number_of(scopes, node).is_some_and(|number| number <= SHORT)
}

fn property_value<'v>(node: Node<'v>, key: &str) -> Option<Node<'v>> {
    node.nodes("properties")
        .into_iter()
        .filter(|_| node.is("ObjectExpression"))
        .find(|entry| {
            entry.is("Property")
                && entry
                    .node("key")
                    .is_some_and(|name| name.is("Identifier") && name.name().as_deref() == Some(key))
        })?
        .node("value")
}

fn is_array_name(node: Option<Node>) -> bool {
    node.is_some_and(|node| node.is("Identifier") && node.name().as_deref() == Some("Array"))
}

fn has_short_elements<'v>(scopes: &Scopes<'_, 'v>, list: Node<'v>) -> bool {
    let total: f64 = list
        .list("elements")
        .into_iter()
        .map(|element| match element.filter(|element| element.is("SpreadElement")) {
            Some(spread)
                if !spread
                    .node("argument")
                    .is_some_and(|argument| is_short_list(scopes, argument)) =>
            {
                SHORT + 1.0
            }
            _ => 1.0,
        })
        .sum();
    total <= SHORT
}

fn is_short_slice<'v>(scopes: &Scopes<'_, 'v>, arguments: &[Option<Node<'v>>]) -> bool {
    let from = arguments.first().copied().flatten();
    let start = if from.is_none() {
        Some(0.0)
    } else {
        number_of(scopes, from)
    };
    let end = number_of(scopes, arguments.get(1).copied().flatten());
    matches!((start, end), (Some(start), Some(end)) if start >= 0.0 && end - start <= SHORT)
}

fn is_short_call<'v>(scopes: &Scopes<'_, 'v>, call: Node<'v>) -> bool {
    let Some(callee) = call.node("callee") else {
        return false;
    };
    let arguments = call.list("arguments");
    let first = arguments.first().copied().flatten();
    if is_array_name(Some(callee)) {
        return arguments.len() == 1 && is_short_number(scopes, first);
    }
    if !callee.is("MemberExpression") {
        return false;
    }
    let method = member_name(callee).unwrap_or_default();
    let object = callee.node("object");
    if object.is_some_and(|object| object.is("Identifier") && object.name().as_deref() == Some("Object")) {
        let value = first.map(|first| resolve_constant(scopes, first));
        return OBJECT_LISTS.contains(&method.as_str())
            && value.is_some_and(|value| {
                let entries = value.nodes("properties");
                value.is("ObjectExpression")
                    && entries.len() as f64 <= SHORT
                    && entries.iter().all(|entry| entry.is("Property"))
            });
    }
    if method == "from" && is_array_name(object) {
        if let Some(first) = first {
            return match property_value(first, "length") {
                Some(length) => is_short_number(scopes, Some(length)),
                None => is_short_list(scopes, first),
            };
        }
    }
    if method == "slice" && is_short_slice(scopes, &arguments) {
        return true;
    }
    (SAME_LENGTH.contains(&method.as_str()) || method == "slice")
        && object.is_some_and(|object| is_short_list(scopes, object))
}

pub fn is_short_list<'v>(scopes: &Scopes<'_, 'v>, list: Node<'v>) -> bool {
    let value = resolve_constant(scopes, list);
    match value.kind() {
        "ArrayExpression" => has_short_elements(scopes, value),
        "NewExpression" if is_array_name(value.node("callee")) => {
            let arguments = value.list("arguments");
            arguments.len() == 1 && is_short_number(scopes, arguments[0])
        }
        "CallExpression" => is_short_call(scopes, value),
        _ => false,
    }
}

pub fn is_short_count<'v>(scopes: &Scopes<'_, 'v>, counted: Node<'v>) -> bool {
    let declarator = counted
        .node("init")
        .filter(|init| init.is("VariableDeclaration"))
        .and_then(|init| init.nodes("declarations").into_iter().next());
    let test = counted.node("test").filter(|test| test.is("BinaryExpression"));
    let (Some(declarator), Some(test)) = (declarator, test) else {
        return false;
    };
    let start = number_of(scopes, declarator.node("init"));
    let end = number_of(scopes, test.node("right"));
    let (Some(start), Some(end)) = (start, end) else {
        return false;
    };
    match test.text("operator").as_deref() {
        Some("<" | "<=") => end - start <= SHORT,
        Some(">" | ">=") => start - end <= SHORT,
        _ => false,
    }
}
