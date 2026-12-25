//! The checked value of a condition, and the message of the error a precondition raises.
use crate::typescript::rules::support::view::{Node, Value};

pub fn unwrapped(node: Node) -> Node {
    let mut node = node;
    while matches!(
        node.kind(),
        "ChainExpression" | "TSNonNullExpression" | "TSAsExpression"
    ) {
        match node.node("expression") {
            Some(inner) => node = inner,
            None => break,
        }
    }
    node
}

pub fn operand_names(node: Node) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    let mut pending = vec![unwrapped(node)];
    let mut index = 0;
    while index < pending.len() {
        let inner = pending[index];
        index += 1;
        if inner.is("Identifier") {
            names.push(inner.name().unwrap_or_default().into_owned());
        } else if inner.is("ThisExpression") {
            names.push("this".to_string());
        } else if inner.is("MemberExpression") {
            if let Some(property) = inner.node("property").filter(|property| property.is("Identifier")) {
                names.push(property.name().unwrap_or_default().into_owned());
                if let Some(object) = inner.node("object") {
                    pending.push(unwrapped(object));
                }
            }
        }
    }
    names.reverse();
    names
}

fn is_null_literal(node: Node) -> bool {
    (node.is("Literal") && node.get("value") == Value::Null && !node.has("regex") && !node.has("bigint"))
        || (node.is("Identifier") && node.name().as_deref() == Some("undefined"))
}

pub fn checked_operand(test: Node) -> Option<Node> {
    let inner = unwrapped(test);
    if inner.is("UnaryExpression") && inner.text("operator").as_deref() == Some("!") {
        return inner.node("argument");
    }
    if inner.is("BinaryExpression") && matches!(inner.text("operator").as_deref(), Some("==" | "===" | "<=" | "<")) {
        return if is_null_literal(inner.node("right")?) {
            inner.node("left")
        } else {
            None
        };
    }
    None
}

pub fn asserted_operand(test: Node) -> Option<Node> {
    let inner = unwrapped(test);
    if inner.is("UnaryExpression") && inner.text("operator").as_deref() == Some("!") {
        return None;
    }
    (!operand_names(inner).is_empty()).then_some(inner)
}

/// `stringValue`: a string literal, or a template without placeholders.
pub fn message_of(node: Option<Node>) -> Option<String> {
    let node = node?;
    if node.is("Literal") {
        return node
            .text("value")
            .map(|text| text.into_owned())
            .filter(|_| matches!(node.get("value"), Value::Text(..)));
    }
    if node.is("TemplateLiteral") && node.nodes("expressions").is_empty() {
        let quasi = node.nodes("quasis").into_iter().next()?;
        let Value::Node(value) = quasi.get("value") else {
            return None;
        };
        return node.view.at(value).text("cooked").map(|text| text.into_owned());
    }
    None
}

pub fn thrown_message(statement: Node) -> Option<String> {
    let body = if statement.is("BlockStatement") {
        statement.nodes("body")
    } else {
        vec![statement]
    };
    let [only] = body[..] else { return None };
    if !only.is("ThrowStatement") {
        return None;
    }
    let thrown = only.node("argument")?;
    if thrown.is("NewExpression") {
        message_of(thrown.list("arguments").into_iter().next().flatten())
    } else {
        None
    }
}
