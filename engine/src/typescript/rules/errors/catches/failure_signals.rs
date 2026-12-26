//! Catch bodies that report the failure without a throw: a boolean predicate that answers `false` (or `true`) when
//! the attempt fails, and a call that records the failure in UI state or shows it to the user.
use super::super::silent::names::last_name;
use super::shapes::{property_name, unwrap};
use crate::typescript::rules::support::nodes::enclosing_function;
use crate::typescript::rules::support::view::{Node, Value};
use regex::Regex;
use std::sync::LazyLock;

const COMPARISONS: [&str; 10] = ["===", "!==", "==", "!=", "<", ">", "<=", ">=", "instanceof", "in"];
static STATE_SETTER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^set[A-Z][A-Za-z0-9_]*$").expect("setter"));
static FAILURE_STATE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)error|fail|invalid|warning|problem").expect("state"));
static NOTIFIERS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:toast|notify|showError|addError|reportError|addToast|showToast|showNotification|enqueueSnackbar)$")
        .expect("notifiers")
});

fn is_boolean_literal(node: Option<Node>) -> bool {
    node.is_some_and(|node| node.is("Literal") && matches!(node.get("value"), Value::Bool(_)))
}

fn is_boolean_value(node: Option<Node>) -> bool {
    let Some(value) = node.map(unwrap) else { return false };
    let operator = value.text("operator");
    match value.kind() {
        "UnaryExpression" => operator.as_deref() == Some("!"),
        "BinaryExpression" => operator.is_some_and(|operator| COMPARISONS.contains(&operator.as_ref())),
        _ => is_boolean_literal(Some(value)),
    }
}

/// `isBooleanFailureReturn`: `return false` in a function whose other returns all answer a boolean.
pub fn is_boolean_failure_return(statement: Node) -> bool {
    let Some(owner) = enclosing_function(statement) else {
        return false;
    };
    if !is_boolean_literal(statement.node("argument")) {
        return false;
    }
    let Some(body) = owner.node("body") else { return false };
    let others: Vec<Node> = body
        .subtree()
        .filter(|node| node.is("ReturnStatement") && *node != statement && enclosing_function(*node) == Some(owner))
        .collect();
    !others.is_empty() && others.iter().all(|other| is_boolean_value(other.node("argument")))
}

fn sets_failure_state(argument: Option<Node>) -> bool {
    argument
        .filter(|argument| argument.is("ObjectExpression"))
        .is_some_and(|object| {
            object.nodes("properties").into_iter().any(|property| {
                let key = property.node("key").filter(|key| key.is("Identifier"));
                property.is("Property")
                    && !property.flag("computed")
                    && key
                        .and_then(|key| key.name())
                        .is_some_and(|name| FAILURE_STATE.is_match(&name))
            })
        })
}

fn names_failure(node: Node) -> bool {
    if node.is("Literal") {
        return matches!(node.get("value"), Value::Text(..))
            && node.text("value").is_some_and(|text| FAILURE_STATE.is_match(&text));
    }
    node.is("Identifier") && node.name().is_some_and(|name| FAILURE_STATE.is_match(&name))
}

/// A `dispatch` whose action names a failure (`dispatch({ type: 'save-failed' })`).
fn dispatches_failure(call: Node) -> bool {
    call.nodes("arguments")
        .into_iter()
        .any(|argument| argument.subtree().any(names_failure))
}

/// `recordsFailureState`: a state setter or `setState` with a failure field, a toast or a notification.
pub fn records_failure_state(call: Node) -> bool {
    let Some(callee) = call.node("callee") else {
        return false;
    };
    let callee_name = if callee.is("MemberExpression") {
        property_name(callee)
    } else {
        last_name(callee)
    };
    if callee_name.as_deref() == Some("dispatch") {
        return dispatches_failure(call);
    }
    if callee.is("Identifier") {
        let name = callee.name().unwrap_or_default();
        return (STATE_SETTER.is_match(&name) && FAILURE_STATE.is_match(&name[3..])) || NOTIFIERS.is_match(&name);
    }
    if !callee.is("MemberExpression") {
        return false;
    }
    let name = property_name(callee).unwrap_or_default();
    if name == "setState" {
        return sets_failure_state(call.nodes("arguments").first().copied());
    }
    callee.node("object").and_then(last_name).as_deref() == Some("toast") || NOTIFIERS.is_match(&name)
}
