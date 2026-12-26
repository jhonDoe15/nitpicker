//! `filterFirst`, `findAsBoolean` and `mapFlat` of `array-steps.mts`.
use super::{method_call, outer};
use crate::typescript::rules::Context;
use crate::typescript::rules::repeated_runs::{member_name, unwrapped};
use crate::typescript::rules::support::fixes::Fixes;
use crate::typescript::rules::support::view::{Node, Value};
use crate::typescript::rules::value_collections::costly_forms::runs::number_value;
use crate::typescript::rules::value_collections::fixes::fixing;
use crate::typescript::rules::value_collections::fixes::steps::{find_boolean_fix, map_flat_fix};

const TEST_OWNERS: &[&str] = &[
    "IfStatement",
    "WhileStatement",
    "DoWhileStatement",
    "ForStatement",
    "ConditionalExpression",
];
const EQUALITY: &[&str] = &["===", "!==", "==", "!="];

const FILTER_FIRST: &str = "`filter(...)` builds a whole array here only to take its first item. Use `find(...)`, which stops at the first match.";
const FIND_AS_BOOLEAN: &str = "`find(...)` is only tested for a match here. Use `some(...)`, which says so and also counts a match whose value is falsy.";
const MAP_FLAT: &str = "`map(...).flat()` walks the items twice and builds an array in between. Use `flatMap(...)`.";

fn is_nothing(node: Node, operator: &str) -> bool {
    let value = unwrapped(node);
    if value.is("Identifier") && value.name().as_deref() == Some("undefined") {
        return true;
    }
    value.is("Literal")
        && value.get("value") == Value::Null
        && value.text("raw").as_deref() == Some("null")
        && operator.chars().count() == 2
}

fn is_first_call(member: Node) -> bool {
    let Some(call) = outer(member).parent().filter(|call| call.is("CallExpression")) else {
        return false;
    };
    let arguments = call.nodes("arguments");
    arguments.len() == 1 && number_value(arguments.first().copied()) == Some(0.0)
}

fn is_callback(node: Option<Node>) -> bool {
    let Some(value) = node.map(unwrapped) else { return false };
    value.is("ArrowFunctionExpression")
        || value.is("FunctionExpression")
        || (value.is("Identifier") && value.name().as_deref() != Some("undefined"))
}

fn is_inline_callback(node: Option<Node>) -> bool {
    node.map(unwrapped)
        .is_some_and(|value| value.is("ArrowFunctionExpression") || value.is("FunctionExpression"))
}

pub fn filter_first(member: Node<'_>) -> Option<(Node<'_>, String)> {
    let (filtered, _) = method_call(member.node("object")?, "filter")?;
    let takes_first = if member.flag("computed") {
        number_value(member.node("property")) == Some(0.0)
    } else {
        member_name(member).as_deref() == Some("at") && is_first_call(member)
    };
    let outer = outer(member);
    let written = outer.parent().is_some_and(|parent| {
        (parent.is("AssignmentExpression") && parent.node("left") == Some(outer)) || parent.is("UpdateExpression")
    });
    let test = filtered.nodes("arguments").first().copied();
    (takes_first && !written && is_callback(test)).then(|| (member, FILTER_FIRST.to_string()))
}

fn is_boolean_use(outer: Node) -> bool {
    let Some(parent) = outer.parent() else { return false };
    if TEST_OWNERS.contains(&parent.kind()) {
        return parent.node("test") == Some(outer);
    }
    if parent.is("UnaryExpression") {
        return parent.text("operator").as_deref() == Some("!");
    }
    let operator = parent.text("operator");
    if parent.is("BinaryExpression") && operator.as_deref().is_some_and(|operator| EQUALITY.contains(&operator)) {
        let other = if parent.node("left") == Some(outer) {
            parent.node("right")
        } else {
            parent.node("left")
        };
        return other.is_some_and(|other| is_nothing(other, operator.as_deref().unwrap_or_default()));
    }
    let callee = parent.node("callee");
    parent.is("CallExpression")
        && parent.nodes("arguments").len() == 1
        && callee.is_some_and(|callee| callee.is("Identifier") && callee.name().as_deref() == Some("Boolean"))
}

pub fn find_as_boolean<'v>(context: &Context, call: Node<'v>) -> Option<(Node<'v>, String, Fixes)> {
    let (found, _) = method_call(call, "find")?;
    let arguments = found.nodes("arguments");
    let takes_callback = arguments.len() == 1 && is_inline_callback(arguments.first().copied());
    (takes_callback && is_boolean_use(outer(call))).then(|| {
        let fixes = fixing(find_boolean_fix(context, found));
        (call, FIND_AS_BOOLEAN.to_string(), fixes)
    })
}

pub fn map_flat<'v>(context: &Context, call: Node<'v>) -> Option<(Node<'v>, String, Fixes)> {
    let (flat, receiver) = method_call(call, "flat")?;
    let depth = flat.nodes("arguments");
    let once = depth.is_empty() || (depth.len() == 1 && number_value(depth.first().copied()) == Some(1.0));
    let (map, _) = method_call(receiver, "map").filter(|_| once)?;
    Some((call, MAP_FLAT.to_string(), fixing(map_flat_fix(context, call, map))))
}
