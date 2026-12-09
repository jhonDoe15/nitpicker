//! `key-shapes.mts`: the runtime parts of a key joined with a short delimiter, in a template, an array `join` or
//! a `+` chain.
use crate::typescript::rules::patterns::syntax::operands_of;
use crate::typescript::rules::security_values::{member_name, resolve_constant, string_value};
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::{Node, Value};
use regex::Regex;
use std::sync::LazyLock;

const MIN_PARTS: usize = 2;

/// JavaScript's `\s`, spelled out: Rust's also has U+0085.
static DELIMITER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[^\p{L}\p{N}\t\n\x{0B}\x{0C}\r \x{A0}\x{1680}\x{2000}-\x{200A}\x{2028}\x{2029}\x{202F}\x{205F}\x{3000}\x{FEFF}]{1,2}$").expect("pattern"));

fn is_delimiter(node: Option<Node>) -> bool {
    DELIMITER.is_match(&string_value(node).unwrap_or_default())
}

fn cooked(quasi: Node) -> String {
    match quasi.get("value") {
        Value::Node(index) => quasi.view.at(index).text("cooked").map(|text| text.into_owned()).unwrap_or_default(),
        _ => String::new(),
    }
}

fn template_parts(node: Node) -> Option<Vec<Node>> {
    let quasis = node.nodes("quasis");
    let separated = quasis.iter().enumerate().any(|(index, quasi)| index > 0 && index + 1 < quasis.len() && DELIMITER.is_match(&cooked(*quasi)));
    let expressions = node.nodes("expressions");
    (separated && expressions.len() >= MIN_PARTS).then_some(expressions)
}

fn join_parts(node: Node) -> Option<Vec<Node>> {
    let callee = node.node("callee")?;
    let property = callee.node("property")?;
    let object = callee.node("object")?;
    if !callee.is("MemberExpression") || callee.flag("computed") || !property.is("Identifier") || member_name(callee).as_deref() != Some("join") || !object.is("ArrayExpression") {
        return None;
    }
    let separator = node.list("arguments").first().copied().flatten();
    let elements = object.list("elements");
    let plain = elements.iter().all(|element| element.is_some_and(|element| !element.is("SpreadElement")));
    (elements.len() >= MIN_PARTS && plain && (separator.is_none() || is_delimiter(separator))).then(|| elements.into_iter().flatten().collect())
}

fn concatenated_parts(node: Node) -> Option<Vec<Node>> {
    let mut operands = operands_of(node, "+");
    operands.sort_by_key(Node::start);
    let is_text = |index: usize| string_value(operands.get(index).copied()).is_some();
    let separated = (1..operands.len().saturating_sub(1)).any(|index| is_delimiter(Some(operands[index])) && !is_text(index - 1) && !is_text(index + 1));
    let parts: Vec<Node> = operands.iter().copied().filter(|operand| string_value(Some(*operand)).is_none()).collect();
    (separated && parts.len() >= MIN_PARTS).then_some(parts)
}

/// `compositeParts`: the parts of the constant a key names, when it joins them with a delimiter.
pub fn composite_parts<'s>(scopes: &Scopes<'_, 's>, node: Node<'s>) -> Option<Vec<Node<'s>>> {
    let value = resolve_constant(scopes, Some(node))?;
    match value.kind() {
        "TemplateLiteral" => template_parts(value),
        "CallExpression" => join_parts(value),
        "BinaryExpression" if value.text("operator").as_deref() == Some("+") => concatenated_parts(value),
        _ => None,
    }
}
