//! `outerValue` and `outerText` of `text-base.mts`: the expression a value is wrapped in.
use crate::typescript::rules::runtime::processes::resolve::wrapped_expression;
use crate::typescript::rules::runtime::walk::name_of;
use crate::typescript::rules::support::view::Node;

const VALUE_WRAPPERS: [&str; 5] = [
    "AwaitExpression",
    "TSAsExpression",
    "TSNonNullExpression",
    "TSSatisfiesExpression",
    "ChainExpression",
];
const TEXT_STEPS: [&str; 4] = ["toString", "trim", "trimEnd", "trimStart"];

/// `outerValue`: the node under the `await`, `as`, `!`, `satisfies` and optional chain wrappers it sits in.
pub fn outer_value(node: Node) -> Node {
    let mut current = node;
    while let Some(parent) = current.parent() {
        if wrapped_expression(parent, &VALUE_WRAPPERS) != Some(current) {
            break;
        }
        current = parent;
    }
    current
}

/// `outerText`: the call of `toString()` or `trim()` a text is the receiver of.
pub fn outer_text(node: Node) -> Option<Node> {
    let member = node
        .parent()
        .filter(|member| member.is("MemberExpression") && member.node("object") == Some(node))?;
    let step = name_of(member.node("property")).is_some_and(|name| TEXT_STEPS.contains(&name.as_str()));
    let call = member
        .parent()
        .filter(|call| call.is("CallExpression") && call.node("callee") == Some(member))?;
    step.then(|| outer_value(call))
}
