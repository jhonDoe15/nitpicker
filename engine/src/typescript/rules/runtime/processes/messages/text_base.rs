//! `text-base.mts`: the value a piece of text is made from, through `String(...)`, `toString()` and `trim()`.
use crate::typescript::rules::runtime::processes::resolve::wrapped_expression;
use crate::typescript::rules::runtime::walk::name_of;
use crate::typescript::rules::support::view::Node;

const TEXT_STEPS: [&str; 4] = ["toString", "trim", "trimEnd", "trimStart"];
const PLAIN_WRAPPERS: [&str; 3] = ["TSAsExpression", "TSNonNullExpression", "ChainExpression"];

/// `plainValue`: the expression under type assertions, non-null assertions and optional chains.
pub fn plain_value(mut node: Node) -> Node {
    while let Some(inner) = wrapped_expression(node, &PLAIN_WRAPPERS) {
        node = inner;
    }
    node
}

fn inner_text(node: Node) -> Option<Node> {
    let plain = plain_value(node);
    if !plain.is("CallExpression") {
        return (plain != node).then_some(plain);
    }
    let callee = plain.node("callee")?;
    if name_of(Some(callee)).as_deref() == Some("String") {
        return plain.list("arguments").first().copied().flatten();
    }
    let step = callee.is("MemberExpression")
        && name_of(callee.node("property")).is_some_and(|name| TEXT_STEPS.contains(&name.as_str()));
    if step { callee.node("object") } else { None }
}

/// `textBase`.
pub fn text_base(node: Node) -> Node {
    let mut current = node;
    while let Some(inner) = inner_text(current) {
        current = inner;
    }
    plain_value(current)
}
