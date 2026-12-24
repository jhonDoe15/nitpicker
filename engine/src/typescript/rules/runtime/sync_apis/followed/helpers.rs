//! `request-handlers/helper-calls.mts`: a function of the file that blocks and is called where blocking matters.
use super::super::contexts::{Enclosing, bound_variable, is_callback_of};
use crate::typescript::rules::fan_out::resolve::Env;
use crate::typescript::rules::react::{is_function, name_of};
use crate::typescript::rules::runtime::processes::resolve::symbol_references;
use crate::typescript::rules::security_values::{defs, variable_of};
use crate::typescript::rules::support::view::Node;

const KEEPING_OPERATORS: [&str; 2] = ["??=", "||="];

fn is_kept_in_place(node: Node) -> bool {
    node.ancestors().any(|ancestor| {
        ancestor.is("AssignmentExpression") && ancestor.text("operator").is_some_and(|operator| KEEPING_OPERATORS.contains(&operator.as_ref()))
    })
}

fn written(node: Node) -> Option<Node> {
    if node.is("AssignmentExpression") {
        return node.node("left");
    }
    let callee = node.node("callee").filter(|callee| node.is("CallExpression") && callee.is("MemberExpression"))?;
    let setter = callee.node("property").is_some_and(|property| property.is("Identifier") && name_of(Some(property)).as_deref() == Some("set"));
    callee.node("object").filter(|_| setter)
}

fn is_outside<'v>(env: Env<'_, '_, 'v>, target: Node<'v>, function: Node<'v>) -> bool {
    let mut root = target;
    while root.is("MemberExpression") {
        let Some(object) = root.node("object") else { return false };
        root = object;
    }
    if root.is("ThisExpression") {
        return true;
    }
    if !root.is("Identifier") {
        return false;
    }
    let declared = variable_of(env.scopes, root).and_then(|_| defs(env.scopes, root).into_iter().next());
    declared.is_none_or(|definition| !definition.name.ancestors().any(|ancestor| ancestor == function))
}

fn writes_state<'v>(env: Env<'_, '_, 'v>, function: Node<'v>) -> bool {
    function.descendants().into_iter().any(|node| written(node).is_some_and(|target| is_outside(env, target, function)))
}

/// `reachedThroughCall`: whether the calling side is an async function, and the function that blocks.
pub fn reached_through_call<'v>(
    env: Env<'_, '_, 'v>,
    node: Node<'v>,
    blocked: impl Fn(Node<'v>) -> Option<Enclosing<'v>>,
) -> Option<Enclosing<'v>> {
    let helper = node.ancestors().filter(|ancestor| is_function(*ancestor)).find(|function| !is_callback_of(*function))?;
    if helper.flag("async") {
        return None;
    }
    let variable = bound_variable(env, helper)?;
    if is_kept_in_place(node) || writes_state(env, helper) {
        return None;
    }
    let found = symbol_references(env, helper, variable)
        .into_iter()
        .map(|reference| reference.identifier)
        .filter_map(|identifier| identifier.parent().filter(|call| call.is("CallExpression") && call.node("callee") == Some(identifier)))
        .filter(|call| !is_kept_in_place(*call))
        .find_map(blocked)?;
    Some(Enclosing { is_async: found.is_async, function: helper })
}
