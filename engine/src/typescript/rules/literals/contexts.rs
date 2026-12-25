//! `literal-contexts` of the preset: discriminant comparisons and lists, and ESLint rule severities.
use super::exemptions::DISCRIMINANT_KEYS;
use crate::typescript::rules::support::view::{Node, Value};

const EQUALITY_OPERATORS: [&str; 4] = ["===", "!==", "==", "!="];
const MEMBERSHIP_METHODS: [&str; 2] = ["includes", "has"];

pub fn is_equality(node: Node) -> bool {
    EQUALITY_OPERATORS.contains(&node.text("operator").unwrap_or_default().as_ref())
}

fn is_discriminant_access(node: Option<Node>) -> bool {
    let access = node
        .map(|node| {
            if node.is("ChainExpression") {
                node.node("expression")
            } else {
                Some(node)
            }
        })
        .flatten();
    access.is_some_and(|access| {
        access.is("MemberExpression")
            && !access.flag("computed")
            && access.node("property").is_some_and(|property| {
                property.is("Identifier") && DISCRIMINANT_KEYS.contains(&property.name().unwrap_or_default().as_ref())
            })
    })
}

pub fn other_side<'v>(node: Node<'v>, parent: Node<'v>) -> Option<Node<'v>> {
    if parent.node("left") == Some(node) {
        parent.node("right")
    } else {
        parent.node("left")
    }
}

pub fn is_discriminant_comparison(node: Node, parent: Node) -> bool {
    parent.is("BinaryExpression") && is_equality(parent) && is_discriminant_access(other_side(node, parent))
}

fn collection_of(array: Node) -> Node {
    let set = array.parent().filter(|parent| {
        parent.is("NewExpression")
            && parent
                .node("callee")
                .is_some_and(|callee| callee.is("Identifier") && callee.name().as_deref() == Some("Set"))
            && parent.list("arguments").first().copied().flatten() == Some(array)
    });
    set.unwrap_or(array)
}

pub fn is_discriminant_list(parent: Node) -> bool {
    if !parent.is("ArrayExpression") {
        return false;
    }
    let collection = collection_of(parent);
    let Some(access) = collection.parent() else {
        return false;
    };
    let Some(call) = access.parent() else { return false };
    access.is("MemberExpression")
        && access.node("object") == Some(collection)
        && MEMBERSHIP_METHODS.contains(
            &access
                .node("property")
                .and_then(|property| property.name())
                .unwrap_or_default()
                .as_ref(),
        )
        && call.is("CallExpression")
        && call.node("callee") == Some(access)
        && is_discriminant_access(call.list("arguments").first().copied().flatten())
}

/// `String(key.value)` holds `/` or `-`: a number has a `-` only in a negative exponent.
fn is_rule_key(key: Node) -> bool {
    match key.get("value") {
        Value::Number(value) => value > 0.0 && value < 1e-6,
        Value::Text(..) if key.has("bigint") => false,
        Value::Text(..) => key.text("value").is_some_and(|text| text.contains(['/', '-'])),
        _ => false,
    }
}

pub fn is_rule_severity(node: Node, parent: Node) -> bool {
    let listed = parent.is("ArrayExpression") && parent.list("elements").first().copied().flatten() == Some(node);
    let Some(property) = (if listed { parent.parent() } else { Some(parent) }) else {
        return false;
    };
    let severity = node.is("Literal") && !node.has("bigint") && node.text("value").as_deref() == Some("error");
    severity
        && property.is("Property")
        && property.node("value") == Some(if listed { parent } else { node })
        && !property.flag("computed")
        && property
            .node("key")
            .is_some_and(|key| key.is("Literal") && is_rule_key(key))
}
