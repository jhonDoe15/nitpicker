//! `call-sites.mts`: whether a function is called from many places or from inside a loop.
use crate::typescript::rules::repeated_runs::invariance::innermost_repeat;
use crate::typescript::rules::security_values::variable_of;
use crate::typescript::rules::support::nodes::name_of;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;

const MANY_CALLS: usize = 3;

fn method_calls(method: Node<'_>) -> Vec<Node<'_>> {
    let name = name_of(method.node("key"));
    let Some(body) = method.parent() else { return Vec::new() };
    body.subtree()
        .filter(|node| {
            node.is("CallExpression")
                && node.node("callee").is_some_and(|callee| {
                    callee.is("MemberExpression")
                        && callee.node("object").is_some_and(|object| object.is("ThisExpression"))
                        && name_of(callee.node("property")) == name
                })
        })
        .collect()
}

fn function_binding(function: Node) -> Option<Node> {
    if function.is("FunctionDeclaration") {
        return function.node("id");
    }
    let parent = function.parent()?;
    if parent.is("VariableDeclarator") {
        parent.node("id").filter(|id| id.is("Identifier"))
    } else {
        None
    }
}

fn function_calls<'v>(scopes: &Scopes<'_, 'v>, binding: Node<'v>) -> Vec<Node<'v>> {
    let Some(symbol) = variable_of(scopes, binding) else {
        return Vec::new();
    };
    scopes
        .references(symbol)
        .into_iter()
        .filter_map(|reference| {
            let parent = reference.identifier.parent()?;
            (parent.is("CallExpression") && parent.node("callee") == Some(reference.identifier)).then_some(parent)
        })
        .collect()
}

fn calls_of<'v>(scopes: &Scopes<'_, 'v>, function: Node<'v>) -> Vec<Node<'v>> {
    if let Some(parent) = function.parent().filter(|parent| {
        parent.is("MethodDefinition") && parent.node("value") == Some(function) && !parent.flag("static")
    }) {
        return method_calls(parent);
    }
    function_binding(function)
        .map(|binding| function_calls(scopes, binding))
        .unwrap_or_default()
}

/// `calledRepeatedly`.
pub fn called_repeatedly(scopes: &Scopes, function: Node) -> bool {
    let calls = calls_of(scopes, function);
    calls.len() >= MANY_CALLS || calls.iter().any(|call| innermost_repeat(*call).is_some())
}
