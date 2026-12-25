use super::failure_signals::{is_boolean_failure_return, records_failure_state};
use super::super::silent::logs::Logs;
use super::super::silent::names::last_name;
use super::super::silent::recovery::{only_parses_text, is_empty_collection, is_empty_object, keeps_failure, recovers, ends_or_throws, returns_a_second_source, retries_until_the_flag_flips, tells_listener};
use super::shapes::{in_catch_scope, log_level, property_name, unwrap};
use crate::typescript::rules::support::view::{Node, Value};
use regex::Regex;
use std::sync::LazyLock;

static FAILURE_CONSTANT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:[A-Z0-9]+_)*(?:FAIL|FAILED|FAILURE|ERROR|ERRORED)(?:_[A-Z0-9]+)*$").expect("failure constant")
});
const RESPONSE_METHODS: [&str; 8] = ["status", "sendStatus", "setFailed", "setStatus", "setStatusCode", "serverError", "throw", "reject"];
static FAILURE_RESULT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^(?:err|error|fail\w*|failure|left|reject\w*)$").unwrap());

pub fn is_error_response(call: Node) -> bool {
    let Some(callee) = call.node("callee") else { return false };
    if callee.is("Identifier") {
        return callee.name().as_deref() == Some("reject");
    }
    if !callee.is("MemberExpression") {
        return false;
    }
    let name = property_name(callee).unwrap_or_default();
    let numeric_first = call.nodes("arguments").first().is_some_and(|first| first.is("Literal") && matches!(first.get("value"), Value::Number(_)));
    RESPONSE_METHODS.contains(&name.as_str()) || (callee.node("object").and_then(last_name).as_deref() == Some("process") && name == "exit") || (name == "code" && numeric_first)
}

pub fn passes_new_error(call: Node) -> bool {
    log_level(call).is_none()
        && call.nodes("arguments").into_iter().any(|argument| {
            let value = unwrap(argument);
            value.is("NewExpression") && value.node("callee").and_then(last_name).is_some_and(|name| name.ends_with("Error"))
        })
}

pub fn is_failure_return(statement: Node) -> bool {
    let Some(value) = statement.node("argument").map(unwrap) else { return false };
    match value.kind() {
        "CallExpression" => value.node("callee").and_then(last_name).is_some_and(|name| FAILURE_RESULT.is_match(&name)),
        "NewExpression" => !is_empty_collection(value),
        "ObjectExpression" => !is_empty_object(value),
        "Identifier" => value.name().is_some_and(|name| names_failure(&name)),
        "MemberExpression" => value.node("property").and_then(|property| property.name()).is_some_and(|name| names_failure(&name)),
        _ => false,
    }
}

fn names_failure(constant: &str) -> bool {
    FAILURE_CONSTANT.is_match(constant) && !constant.starts_with("NO_") && !constant.contains("_NO_")
}

pub fn pattern_names(pattern: Option<Node>) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    let mut pending: Vec<Node> = pattern.into_iter().collect();
    while let Some(node) = pending.pop() {
        match node.kind() {
            "Identifier" => names.extend(node.name().map(|name| name.to_string())),
            "ObjectPattern" => pending.extend(node.nodes("properties").into_iter().map(|item| if item.is("Property") { item.node("value").unwrap_or(item) } else { item })),
            "ArrayPattern" => pending.extend(node.list("elements").into_iter().flatten()),
            "AssignmentPattern" => pending.extend(node.node("left")),
            "RestElement" => pending.extend(node.node("argument")),
            _ => {}
        }
    }
    names
}

fn assigned_root(assignment: Node) -> Option<Node> {
    let target = unwrap(assignment.node(if assignment.is("UpdateExpression") { "argument" } else { "left" })?);
    if !(target.is("Identifier") || target.is("MemberExpression")) {
        return None;
    }
    let mut root = target;
    while root.is("MemberExpression") {
        root = unwrap(root.node("object")?);
    }
    Some(root)
}

fn records_outside(assignment: Node, declared: &[String]) -> bool {
    assigned_root(assignment).is_some_and(|root| !(root.is("Identifier") && root.name().is_some_and(|name| declared.iter().any(|known| known.as_str() == name))))
}

fn declared_names(handler: Node) -> Vec<String> {
    let mut names = pattern_names(handler.node("param"));
    for node in handler.descendants() {
        match node.kind() {
            "VariableDeclarator" => names.extend(pattern_names(node.node("id"))),
            "FunctionDeclaration" | "ClassDeclaration" => names.extend(pattern_names(node.node("id"))),
            _ => {}
        }
    }
    names
}

pub fn handles_in_body<'s>(logs: &Logs<'_, '_, 's>, handler: Node<'s>) -> bool {
    let scoped: Vec<Node> = handler.subtree().filter(|node| in_catch_scope(*node, handler)).collect();
    let declared = declared_names(handler);
    only_parses_text(handler) || retries_until_the_flag_flips(handler) || scoped.into_iter().any(|node| match node.kind() {
        "ThrowStatement" => true,
        "ReturnStatement" => is_failure_return(node) || is_boolean_failure_return(node) || recovers(logs, node) || returns_a_second_source(logs, node, handler),
        "ExpressionStatement" => recovers(logs, node),
        "CallExpression" => {
            is_error_response(node)
                || passes_new_error(node)
                || records_failure_state(node)
                || keeps_failure(node)
                || tells_listener(node)
                || ends_or_throws(node)
        }
        "AssignmentExpression" | "UpdateExpression" => records_outside(node, &declared),
        _ => false,
    })
}
