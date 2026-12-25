//! `syntax-nodes.mts`: the nodes under a node, and the globals a name or a member call stands for.
use crate::typescript::rules::fan_out::resolve::Env;
use crate::typescript::rules::runtime::walk::walk;
use crate::typescript::rules::security_values::{defs, is_function_node, member_name, unwrapped};
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::timeouts::config::constant_of;

const GLOBAL_OBJECTS: [&str; 4] = ["globalThis", "window", "self", "global"];

/// `nodesIn`: a node and everything under it.
pub fn nodes_in<'v>(root: Option<Node<'v>>) -> Vec<Node<'v>> {
    root.map(|root| std::iter::once(root).chain(root.subtree()).collect())
        .unwrap_or_default()
}

/// `ownNodesIn`: a node and everything under it outside the functions nested in it.
pub fn own_nodes_in<'v>(root: Node<'v>) -> Vec<Node<'v>> {
    walk(root, |node| node != root && is_function_node(node))
}

/// `isGlobalName`: an identifier of that name that nothing declares.
pub fn is_global_name(env: Env, node: Option<Node>, name: &str) -> bool {
    node.is_some_and(|node| {
        node.is("Identifier") && node.name().as_deref() == Some(name) && defs(env.scopes, node).is_empty()
    })
}

fn is_global_value<'v>(env: Env<'_, '_, 'v>, node: Option<Node<'v>>, name: &str) -> bool {
    let Some(target) = constant_of(env.scopes, node) else {
        return false;
    };
    if !target.is("MemberExpression") {
        return is_global_name(env, Some(target), name);
    }
    let owner = target.node("object").map(unwrapped);
    let global = owner.and_then(|owner| owner.is("Identifier").then(|| owner.name()).flatten());
    member_name(target).as_deref() == Some(name)
        && global.is_some_and(|global| GLOBAL_OBJECTS.contains(&global.as_ref()) && is_global_name(env, owner, &global))
}

/// `globalMemberCall`: a call of `Owner.method` where `Owner` is the global of that name.
pub fn global_member_call<'v>(env: Env<'_, '_, 'v>, node: Option<Node<'v>>, qualified: &str) -> bool {
    let Some((owner, method)) = qualified.split_once('.') else {
        return false;
    };
    let callee = node
        .filter(|node| node.is("CallExpression"))
        .and_then(|node| node.node("callee"))
        .map(unwrapped);
    callee.is_some_and(|callee| {
        callee.is("MemberExpression")
            && member_name(callee).as_deref() == Some(method)
            && is_global_value(env, callee.node("object"), owner)
    })
}

/// `isGlobalTimerCall`.
pub fn is_global_timer_call<'v>(env: Env<'_, '_, 'v>, node: Option<Node<'v>>) -> bool {
    node.is_some_and(|node| node.is("CallExpression") && is_global_value(env, node.node("callee"), "setTimeout"))
}

/// `isPromiseConstruction`.
pub fn is_promise_construction<'v>(env: Env<'_, '_, 'v>, node: Option<Node<'v>>) -> bool {
    node.is_some_and(|node| node.is("NewExpression") && is_global_value(env, node.node("callee"), "Promise"))
}
