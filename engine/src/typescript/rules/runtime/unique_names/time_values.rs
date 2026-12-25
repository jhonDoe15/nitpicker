//! `time-values.mts`: whether a text is made from the clock alone, followed through constants.
use crate::typescript::rules::fan_out::resolve::Env;
use crate::typescript::rules::runtime::walk::name_of;
use crate::typescript::rules::support::nodes::{ASSERTION_FORMS, unwrap};
use crate::typescript::rules::support::view::{Node, Value};

const PATH_JOINS: [&str; 2] = ["join", "resolve"];
const WRAPPERS: [&str; 3] = ["String", "Number", "BigInt"];
const MAX_DEPTH: usize = 6;

#[derive(Clone, Copy, PartialEq)]
enum Time {
    Clock,
    Constant,
}

fn is_named_call(node: Node, owner: &str, method: &str) -> bool {
    let Some(callee) = node
        .node("callee")
        .filter(|callee| node.is("CallExpression") && callee.is("MemberExpression") && !callee.flag("computed"))
    else {
        return false;
    };
    name_of(callee.node("object")).as_deref() == Some(owner)
        && name_of(callee.node("property")).as_deref() == Some(method)
}

pub fn is_tmpdir_call(node: Node) -> bool {
    let Some(callee) = node.node("callee").filter(|_| node.is("CallExpression")) else {
        return false;
    };
    name_of(Some(callee)).as_deref() == Some("tmpdir")
        || (callee.is("MemberExpression") && name_of(callee.node("property")).as_deref() == Some("tmpdir"))
}

pub fn is_join(node: Node) -> bool {
    let Some(callee) = node.node("callee").filter(|_| node.is("CallExpression")) else {
        return false;
    };
    let name = if callee.is("MemberExpression") {
        name_of(callee.node("property"))
    } else {
        name_of(Some(callee))
    };
    name.is_some_and(|name| PATH_JOINS.contains(&name.as_str()))
}

fn is_clock_call(node: Node) -> bool {
    is_named_call(node, "Date", "now") || is_named_call(node, "performance", "now")
}

fn is_new_date(node: Node) -> bool {
    node.is("NewExpression")
        && name_of(node.node("callee")).as_deref() == Some("Date")
        && node.list("arguments").is_empty()
}

fn is_fixed_time(value: Node) -> bool {
    value.is("Literal") || is_tmpdir_call(value)
}

fn mix_kind(kinds: &[Option<Time>]) -> Option<Time> {
    if kinds.contains(&None) {
        return None;
    }
    Some(if kinds.contains(&Some(Time::Clock)) {
        Time::Clock
    } else {
        Time::Constant
    })
}

fn call_children(value: Node) -> Vec<Node> {
    let Some(callee) = value.node("callee") else {
        return Vec::new();
    };
    if !callee.is("MemberExpression") {
        return if name_of(Some(callee)).is_some_and(|name| WRAPPERS.contains(&name.as_str())) {
            value.nodes("arguments")
        } else {
            Vec::new()
        };
    }
    if name_of(callee.node("object")).as_deref() == Some("Math") {
        return if name_of(callee.node("property")).as_deref() == Some("random") {
            Vec::new()
        } else {
            value.nodes("arguments")
        };
    }
    callee.node("object").into_iter().collect()
}

fn time_children(value: Node) -> Vec<Node> {
    if is_clock_call(value) || is_new_date(value) || is_fixed_time(value) {
        return Vec::new();
    }
    match value.kind() {
        "TemplateLiteral" => value.nodes("expressions"),
        "BinaryExpression" => value.node("left").into_iter().chain(value.node("right")).collect(),
        "UnaryExpression" if matches!(value.text("operator").as_deref(), Some("+" | "-")) => {
            value.node("argument").into_iter().collect()
        }
        "CallExpression" => call_children(value),
        _ => Vec::new(),
    }
}

fn call_kind(value: Node, results: &[Option<Time>]) -> Option<Time> {
    let callee = value.node("callee")?;
    if !callee.is("MemberExpression") {
        return if name_of(Some(callee)).is_some_and(|name| WRAPPERS.contains(&name.as_str())) {
            mix_kind(results)
        } else {
            None
        };
    }
    if name_of(callee.node("object")).as_deref() == Some("Math") {
        return if name_of(callee.node("property")).as_deref() == Some("random") {
            None
        } else {
            mix_kind(results)
        };
    }
    results.first().copied().flatten().filter(|kind| *kind == Time::Clock)
}

fn time_of(value: Node, results: &[Option<Time>]) -> Option<Time> {
    if is_clock_call(value) || is_new_date(value) {
        return Some(Time::Clock);
    }
    if is_fixed_time(value) {
        return Some(Time::Constant);
    }
    match value.kind() {
        "TemplateLiteral" | "BinaryExpression" => mix_kind(results),
        "UnaryExpression" if matches!(value.text("operator").as_deref(), Some("+" | "-")) => {
            results.first().copied().flatten()
        }
        "CallExpression" => call_kind(value, results),
        _ => None,
    }
}

fn resolved<'v>(env: Env<'_, '_, 'v>, node: Node<'v>) -> Node<'v> {
    env.resolve_constant(Some(unwrap(node, ASSERTION_FORMS)))
        .unwrap_or(node)
}

fn time_kind<'v>(env: Env<'_, '_, 'v>, node: Node<'v>, depth: usize) -> Option<Time> {
    if depth > MAX_DEPTH {
        return None;
    }
    let value = resolved(env, node);
    let results: Vec<Option<Time>> = time_children(value)
        .into_iter()
        .map(|child| time_kind(env, child, depth + 1))
        .collect();
    time_of(value, &results)
}

/// `hasClock`.
pub fn has_clock<'v>(env: Env<'_, '_, 'v>, node: Node<'v>) -> bool {
    time_kind(env, node, 0) == Some(Time::Clock)
}

fn has_string_part(node: Node) -> bool {
    let mut pending = vec![node];
    while let Some(item) = pending.pop() {
        if item.is("TemplateLiteral") || (item.is("Literal") && matches!(item.get("value"), Value::Text(..))) {
            return true;
        }
        if item.is("BinaryExpression") && item.text("operator").as_deref() == Some("+") {
            pending.extend(item.node("left").into_iter().chain(item.node("right")));
        }
    }
    false
}

fn is_bare_number(node: Node) -> bool {
    is_clock_call(node) || (node.is("UnaryExpression") && node.node("argument").is_some_and(is_clock_call))
}

/// `isTimeOnlyText`: a text, or a path, whose parts are the clock and constants.
pub fn is_time_only_text<'v>(env: Env<'_, '_, 'v>, node: Node<'v>) -> bool {
    let value = unwrap(node, ASSERTION_FORMS);
    if is_join(value) {
        let kinds: Vec<Option<Time>> = value
            .nodes("arguments")
            .into_iter()
            .map(|argument| time_kind(env, argument, 0))
            .collect();
        return mix_kind(&kinds) == Some(Time::Clock);
    }
    let is_text = value.is("TemplateLiteral")
        || value.is("CallExpression")
        || (value.is("BinaryExpression") && has_string_part(value));
    is_text && time_kind(env, value, 0) == Some(Time::Clock) && !is_bare_number(value)
}

/// `mentionsTmpdir`.
pub fn mentions_tmpdir(node: Node) -> bool {
    let mut pending = vec![node];
    while let Some(item) = pending.pop() {
        if is_tmpdir_call(item) {
            return true;
        }
        match item.kind() {
            "TemplateLiteral" => pending.extend(item.nodes("expressions")),
            "BinaryExpression" => pending.extend(item.node("left").into_iter().chain(item.node("right"))),
            "CallExpression" if is_join(item) => pending.extend(item.nodes("arguments")),
            _ => {}
        }
    }
    false
}
