//! Test-code rules of the ESLint plugin on what a test asserts, how it waits and what it sets up:
//! `no-partial-output-assertion`, `no-fixed-sleep-synchronization`, `no-first-test-charged-setup` and
//! `integration-test-uses-approved-harness`.
pub mod approved_harness;
pub mod charged_setup;
pub mod fixed_sleep;
pub mod partial_output;
mod runner_assertions;

use crate::typescript::rules::security_values::{defs, resolve_constant};
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::{Node, Value};

/// `isExpectCall`: `expect(...)` or `expect.<member>(...)`.
pub fn is_expect_call(node: Option<Node>) -> bool {
    let Some(callee) = node.filter(|node| node.is("CallExpression")).and_then(|call| call.node("callee")) else { return false };
    if callee.is("Identifier") {
        return callee.name().as_deref() == Some("expect");
    }
    let object = callee.node("object").filter(|object| callee.is("MemberExpression") && object.is("Identifier"));
    object.is_some_and(|object| object.name().as_deref() == Some("expect"))
}

/// `isTextArgument`: a string literal or a template literal.
pub fn is_text_argument(node: Option<Node>) -> bool {
    node.is_some_and(|node| (node.is("Literal") && matches!(node.get("value"), Value::Text(..))) || node.is("TemplateLiteral"))
}

const ARRAY_METHODS: [&str; 7] = ["map", "filter", "flatMap", "sort", "reverse", "toSorted", "toReversed"];
const ARRAY_TYPE_NAMES: [&str; 2] = ["Array", "ReadonlyArray"];

fn is_array_type(kind: Node) -> bool {
    match kind.kind() {
        "TSTypeOperator" => kind.node("typeAnnotation").is_some_and(is_array_type),
        "TSTypeReference" => kind
            .node("typeName")
            .is_some_and(|name| name.is("Identifier") && name.name().is_some_and(|name| ARRAY_TYPE_NAMES.contains(&name.as_ref()))),
        "TSArrayType" | "TSTupleType" => true,
        _ => false,
    }
}

fn builds_array(call: Node) -> bool {
    let callee = call.node("callee").filter(|callee| callee.is("MemberExpression") && !callee.flag("computed"));
    let Some(property) = callee.and_then(|callee| callee.node("property")).filter(|property| property.is("Identifier")) else { return false };
    let Some(method) = property.name() else { return false };
    let object = callee.and_then(|callee| callee.node("object")).filter(|object| object.is("Identifier")).and_then(|object| object.name());
    match object.as_deref() {
        Some("Array") => matches!(method.as_ref(), "from" | "of"),
        Some("Object") => matches!(method.as_ref(), "keys" | "values" | "entries"),
        _ => ARRAY_METHODS.contains(&method.as_ref()),
    }
}

/// `isKnownArray`: an array literal, a call that builds an array, or a name declared with an array type.
pub fn is_known_array<'s>(scopes: &Scopes<'_, 's>, node: Option<Node<'s>>) -> bool {
    let Some(node) = node else { return false };
    if node.is("Identifier") {
        let declared = match defs(scopes, node).as_slice() {
            [definition] => definition.name.node("typeAnnotation").and_then(|annotation| annotation.node("typeAnnotation")),
            _ => None,
        };
        if declared.is_some_and(is_array_type) {
            return true;
        }
    }
    resolve_constant(scopes, Some(node)).is_some_and(|value| value.is("ArrayExpression") || (value.is("CallExpression") && builds_array(value)))
}

/// `isFragmentPattern`: a regular expression literal not anchored `^...$`.
pub fn is_fragment_pattern(node: Option<Node>) -> bool {
    let Some(node) = node.filter(|node| node.is("Literal")) else { return false };
    let Value::Node(at) = node.get("regex") else { return false };
    let regex = node.view.at(at);
    let pattern = regex.text("pattern").unwrap_or_default();
    let flags = regex.text("flags").unwrap_or_default();
    flags.contains('m') || !is_anchored(&pattern, flags.contains('v'))
}

/// `isAnchoredPattern`: every top-level alternative starts with `^` and ends with an unescaped `$`.
fn is_anchored(pattern: &str, nested_classes: bool) -> bool {
    let (mut depth, mut classes, mut escaped) = (0usize, 0usize, false);
    let (mut first, mut starts, mut ends) = (true, false, false);
    for character in pattern.chars() {
        let plain = !escaped && classes == 0;
        if plain && depth == 0 && character == '|' {
            if !(starts && ends) {
                return false;
            }
            (first, starts, ends) = (true, false, false);
            continue;
        }
        starts = if first { character == '^' } else { starts };
        first = false;
        ends = plain && character == '$';
        match character {
            _ if escaped => escaped = false,
            '\\' => escaped = true,
            '[' if classes == 0 || nested_classes => classes += 1,
            ']' => classes = classes.saturating_sub(1),
            _ if classes > 0 => {}
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    starts && ends
}

/// `isFragmentMatch`.
pub fn is_fragment_match(node: Option<Node>) -> bool {
    is_fragment_pattern(node) || is_text_argument(node)
}

/// The links of a matcher chain from the callee's object down, along member objects.
pub fn member_links(callee: Node) -> Vec<Node> {
    crate::typescript::rules::test_quality::test_calls::chain_of(callee.node("object"), |link| {
        if link.is("MemberExpression") { link.node("object") } else { None }
    })
}
