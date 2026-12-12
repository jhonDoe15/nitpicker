//! `repeated-starts.mts`: whether a call runs once for each of many items, in a loop or a fan-out.
use crate::typescript::rules::runtime::catch_names::{declared_symbol, keep_references};
use crate::typescript::rules::fan_out::resolve::Env;
use crate::typescript::rules::support::view::Node;
use oxc_semantic::SymbolId;

const FAN_OUTS: [&str; 11] =
    ["map", "forEach", "flatMap", "all", "allSettled", "pMap", "mapLimit", "eachLimit", "mapConcurrent", "parallel", "limit"];
const LOOPS: [&str; 5] = ["ForStatement", "ForOfStatement", "ForInStatement", "WhileStatement", "DoWhileStatement"];

fn is_function(node: Node) -> bool {
    matches!(node.kind(), "FunctionDeclaration" | "FunctionExpression" | "ArrowFunctionExpression")
}

fn is_fan_out_callback(function: Node) -> bool {
    let Some(parent) = function.parent().filter(|parent| parent.is("CallExpression")) else { return false };
    if !parent.list("arguments").into_iter().flatten().any(|argument| argument == function) {
        return false;
    }
    let Some(callee) = parent.node("callee") else { return false };
    let name = if callee.is("MemberExpression") { callee.node("property") } else { Some(callee) };
    name.and_then(|name| name.name()).is_some_and(|name| FAN_OUTS.contains(&name.as_ref()))
}

fn repeated_in_function(node: Node) -> (bool, Option<Node>) {
    for ancestor in node.ancestors() {
        if LOOPS.contains(&ancestor.kind()) {
            return (true, None);
        }
        if is_function(ancestor) {
            return (is_fan_out_callback(ancestor), Some(ancestor));
        }
    }
    (false, None)
}

fn function_binding(function: Node) -> Option<Node> {
    if function.is("FunctionDeclaration") {
        return function.node("id");
    }
    let parent = function.parent().filter(|parent| parent.is("VariableDeclarator"))?;
    parent.node("id").filter(|id| id.is("Identifier"))
}

fn repeats_through(identifier: Node) -> bool {
    let Some(call) = identifier.parent().filter(|call| call.is("CallExpression")) else { return false };
    let called = call.node("callee") == Some(identifier);
    let passed = call.list("arguments").into_iter().flatten().any(|argument| argument == identifier);
    (called && repeated_in_function(call).0) || (passed && is_fan_out_callback(identifier))
}

/// The variable `findVariable` finds for the binding: ESLint starts a function declaration's name lookup in the
/// function's own scope, so a parameter or body declaration of the same name shadows the function itself.
fn binding_symbol<'v>(env: Env<'_, '_, 'v>, function: Node<'v>, binding: Node<'v>) -> Option<SymbolId> {
    let inner = function.is("FunctionDeclaration").then(|| function.node("body")).flatten();
    match inner.zip(binding.name()) {
        Some((body, name)) => env.scopes.variable_by_name(&name, body.start()),
        None => declared_symbol(env.scopes, binding),
    }
}

/// `startsRepeatedly`.
pub fn starts_repeatedly<'v>(env: Env<'_, '_, 'v>, node: Node<'v>) -> bool {
    let (repeated, function) = repeated_in_function(node);
    let Some(function) = function.filter(|_| !repeated) else { return repeated };
    let Some(binding) = function_binding(function) else { return false };
    let Some(symbol) = binding_symbol(env, function, binding) else { return false };
    keep_references(env.scopes, symbol, env.scopes.references_with_types(symbol)).into_iter().any(|reference| repeats_through(reference.identifier))
}
