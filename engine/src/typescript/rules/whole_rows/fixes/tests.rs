//! `test-rewrite`: which way a comparison of a found row with `null`, or of a count with `0` or `1`, tests
//! existence, and `placed`, which wraps a rewritten expression in parentheses where its place needs them.
use crate::typescript::rules::support::view::{Node, Value};
use crate::typescript::rules::writes::syntax::unwrapped;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Polarity {
    Present,
    Absent,
}

const STANDALONE: [&str; 9] = [
    "IfStatement",
    "WhileStatement",
    "DoWhileStatement",
    "ReturnStatement",
    "VariableDeclarator",
    "ArrowFunctionExpression",
    "ExpressionStatement",
    "LogicalExpression",
    "ConditionalExpression",
];

fn side_of<'v>(binary: Node<'v>, operand: Node<'v>) -> Option<Node<'v>> {
    if binary.node("left") == Some(operand) {
        binary.node("right")
    } else {
        binary.node("left")
    }
}

fn operator(binary: Node) -> String {
    binary
        .text("operator")
        .map(|operator| operator.into_owned())
        .unwrap_or_default()
}

/// `nullPolarity`.
pub fn null_polarity(binary: Node, operand: Node) -> Option<Polarity> {
    let other = unwrapped(side_of(binary, operand)?);
    let operator = operator(binary);
    let strict = operator.len() == 3;
    let is_null = other.is("Literal") && other.text("raw").as_deref() == Some("null");
    let is_undefined = other.is("Identifier") && other.name().as_deref() == Some("undefined");
    if !(is_null || (is_undefined && !strict)) {
        return None;
    }
    match operator.as_str() {
        "!==" | "!=" => Some(Polarity::Present),
        "===" | "==" => Some(Polarity::Absent),
        _ => None,
    }
}

/// `countPolarity`.
pub fn count_polarity(binary: Node, operand: Node) -> Option<Polarity> {
    let other = unwrapped(side_of(binary, operand)?);
    let written = operator(binary);
    let operator = if binary.node("left") == Some(operand) {
        written.as_str()
    } else {
        match written.as_str() {
            ">" => "<",
            "<" => ">",
            ">=" => "<=",
            "<=" => ">=",
            other => other,
        }
    };
    let (polarity, bound) = match operator {
        ">" | "!==" | "!=" => (Polarity::Present, 0.0),
        ">=" => (Polarity::Present, 1.0),
        "<" => (Polarity::Absent, 1.0),
        "<=" | "===" | "==" => (Polarity::Absent, 0.0),
        _ => return None,
    };
    let literal = if other.is("Literal") {
        other.get("value")
    } else {
        Value::Null
    };
    matches!(literal, Value::Number(number) if number == bound).then_some(polarity)
}

pub fn negated(text: &str) -> String {
    format!("!{text}")
}

fn is_operand(node: Node, parent: Node) -> bool {
    if parent.is("CallExpression") || parent.is("NewExpression") {
        return parent.list("arguments").contains(&Some(node));
    }
    if parent.is("Property") {
        return parent.node("value") == Some(node)
            && parent.parent().is_some_and(|object| object.is("ObjectExpression"));
    }
    if parent.is("AssignmentExpression") {
        return parent.node("right") == Some(node);
    }
    parent.is("ArrayExpression") || parent.is("TemplateLiteral")
}

/// `placed`.
pub fn placed(node: Node, text: &str) -> String {
    let safe = node.parent().is_some_and(|parent| {
        STANDALONE.iter().any(|kind| parent.is(kind))
            || is_operand(node, parent)
            || (parent.is("UnaryExpression") && parent.text("operator").as_deref() == Some("!"))
    });
    if safe { text.to_string() } else { format!("({text})") }
}
