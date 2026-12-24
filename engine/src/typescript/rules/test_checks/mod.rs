//! Test-code rules of the ESLint plugin on what a test asserts, how it waits and what it sets up:
//! `no-partial-output-assertion`, `no-fixed-sleep-synchronization`, `no-first-test-charged-setup` and
//! `integration-test-uses-approved-harness`.
pub mod approved_harness;
pub mod charged_setup;
pub mod fixed_sleep;
pub mod partial_output;
mod runner_assertions;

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
