//! The function helpers of `close-scopes.mts` and the cleanup-function test of `cleanup-steps.mts`.
use crate::typescript::rules::runtime::walk::name_of;
use crate::typescript::rules::support::view::{Node, Value};

const CLOSE_NAMES: &[&str] = &[
    "close", "dispose", "destroy", "shutdown", "stop", "teardown", "disconnect", "end", "onModuleDestroy", "onApplicationShutdown",
    "beforeApplicationShutdown",
];
const TEST_HOOKS: &[&str] = &["afterAll", "afterEach", "after"];
const SHUTDOWN_HOOKS: &[&str] = &["onClose", "onShutdown", "onExit"];
const SIGNALS: &[&str] = &["SIGTERM", "SIGINT", "SIGHUP", "beforeExit"];

pub fn is_function(node: Node) -> bool {
    matches!(node.kind(), "FunctionDeclaration" | "FunctionExpression" | "ArrowFunctionExpression")
}

/// `unwrapExpression`: the node under `as`, `satisfies`, `!` and optional chains.
pub fn unwrap_expression(mut node: Node) -> Node {
    while matches!(node.kind(), "TSAsExpression" | "TSSatisfiesExpression" | "TSNonNullExpression" | "ChainExpression") {
        match node.node("expression") {
            Some(inner) => node = inner,
            None => break,
        }
    }
    node
}

/// The value of a string literal.
pub fn literal_string(node: Node) -> Option<String> {
    if !node.is("Literal") {
        return None;
    }
    match node.get("value") {
        value @ Value::Text(..) => node.view.text(value).map(|text| text.into_owned()),
        _ => None,
    }
}

fn key_name(key: Node, computed: bool) -> Option<String> {
    if key.is("Identifier") && !computed {
        return name_of(Some(key));
    }
    if let Some(text) = literal_string(key) {
        return Some(text);
    }
    if key.is("MemberExpression") && name_of(key.node("object")).as_deref() == Some("Symbol") {
        return matches!(name_of(key.node("property")).as_deref(), Some("dispose" | "asyncDispose")).then(|| "dispose".to_string());
    }
    None
}

/// `functionName`.
pub fn function_name(function: Node) -> Option<String> {
    if let Some(id) = function.node("id") {
        return name_of(Some(id));
    }
    let parent = function.parent()?;
    match parent.kind() {
        "MethodDefinition" | "Property" | "PropertyDefinition" => {
            if parent.node("value") != Some(function) {
                return None;
            }
            key_name(parent.node("key")?, parent.flag("computed"))
        }
        "VariableDeclarator" if parent.node("init") == Some(function) => name_of(parent.node("id")),
        "AssignmentExpression" if parent.node("right") == Some(function) => {
            let left = parent.node("left")?;
            name_of(Some(left)).or_else(|| left.is("MemberExpression").then(|| name_of(left.node("property"))).flatten())
        }
        _ => None,
    }
}

fn callee_name(callee: Node) -> Option<String> {
    name_of(if callee.is("MemberExpression") { callee.node("property") } else { Some(callee) })
}

fn hook_callback(function: Node) -> bool {
    let Some(call) = function.parent().filter(|call| call.is("CallExpression")) else { return false };
    let arguments = call.list("arguments");
    if !arguments.iter().any(|argument| *argument == Some(function)) {
        return false;
    }
    let name = call.node("callee").and_then(callee_name).unwrap_or_default();
    let first = arguments.first().copied().flatten().and_then(literal_string);
    let first = first.as_deref();
    TEST_HOOKS.contains(&name.as_str())
        || SHUTDOWN_HOOKS.contains(&name.as_str())
        || (name == "addHook" && first.is_some_and(|value| SHUTDOWN_HOOKS.contains(&value)))
        || (matches!(name.as_str(), "on" | "once") && first.is_some_and(|value| SIGNALS.contains(&value)))
}

/// `isCleanupFunction`.
pub fn is_cleanup_function(function: Node) -> bool {
    function_name(function).is_some_and(|name| CLOSE_NAMES.contains(&name.as_str())) || hook_callback(function)
}
