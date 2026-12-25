//! The preset's filter on the rule's reports, the syntax part: bit tests, comparator chains and `|| 0` fallbacks.
use crate::typescript::rules::support::view::{Node, Value};
use regex::Regex;
use std::sync::LazyLock;

const BIT_OPERATORS: &[&str] = &["&", "|", "^", "<<", ">>", ">>>"];
const ARITHMETIC_OPERATORS: &[&str] = &["-", "+", "*", "/", "%", "**"];

fn operator(node: Node) -> Option<String> {
    node.text("operator").map(|text| text.into_owned())
}

fn unwrapped(node: Node) -> Node {
    if node.is("ChainExpression") {
        node.node("expression").unwrap_or(node)
    } else {
        node
    }
}

fn returned_value(node: Node) -> Node {
    let value = unwrapped(node);
    match value.node("body") {
        Some(body) if value.is("ArrowFunctionExpression") && value.flag("expression") => unwrapped(body),
        _ => value,
    }
}

fn is_bit_test(node: Node) -> bool {
    let value = returned_value(node);
    value.is("BinaryExpression") && operator(value).is_some_and(|operator| BIT_OPERATORS.contains(&operator.as_str()))
}

/// `calleeName`: an identifier's name or a member's non-computed property name, else nothing.
fn callee_name(callee: Node) -> String {
    let name = if callee.is("Identifier") {
        callee.name()
    } else if callee.is("MemberExpression") && !callee.flag("computed") {
        callee.node("property").and_then(|property| property.name())
    } else {
        None
    };
    name.map(|name| name.into_owned()).unwrap_or_default()
}

fn is_comparison(node: Node) -> bool {
    static COMPARATOR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(?:compare|localeCompare$)").expect("pattern"));
    let value = unwrapped(node);
    if value.is("BinaryExpression") {
        return operator(value).is_some_and(|operator| ARITHMETIC_OPERATORS.contains(&operator.as_str()));
    }
    value.is("CallExpression")
        && value
            .node("callee")
            .is_some_and(|callee| COMPARATOR.is_match(&callee_name(callee)))
}

fn is_logical(node: Node, operators: &[&str]) -> bool {
    node.is("LogicalExpression") && operator(node).is_some_and(|operator| operators.contains(&operator.as_str()))
}

fn or_chain_top(node: Node) -> Option<Node> {
    let mut top = None;
    for parent in node.ancestors() {
        if !is_logical(parent, &["||"]) {
            return top;
        }
        top = Some(parent);
    }
    top
}

fn is_comparator_chain_link(node: Node) -> bool {
    let top = or_chain_top(node);
    top.is_some()
        && is_comparison(node)
        && top
            .and_then(|top| top.node("right"))
            .is_some_and(|right| !unwrapped(right).is("Literal"))
}

fn is_zero(node: Node) -> bool {
    node.is("Literal") && node.text("bigint").is_none() && node.get("value") == Value::Number(0.0)
}

fn falls_back_to_zero(node: Node) -> bool {
    let mut child = node;
    for parent in node.ancestors() {
        if !is_logical(parent, &["||", "&&"]) {
            return false;
        }
        let left = parent.node("left") == Some(child);
        if is_logical(parent, &["||"]) && left && parent.node("right").is_some_and(is_zero) {
            return true;
        }
        child = parent;
    }
    false
}

/// Whether the preset drops the report on this node for a reason the syntax shows.
pub fn drops_by_syntax(node: Node) -> bool {
    is_bit_test(node) || is_comparator_chain_link(node) || falls_back_to_zero(node)
}
