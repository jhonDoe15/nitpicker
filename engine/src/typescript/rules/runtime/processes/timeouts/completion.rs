//! `process-completion.mts`: whether the code around a call waits for the child it starts to end.
use super::keys::member_name;
use crate::typescript::rules::fan_out::resolve::{Env, is_function_node};
use crate::typescript::rules::runtime::catch_names::{declared_symbol, defs_of, variable_references};
use crate::typescript::rules::support::scope::DefKind;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::test_assertions::unowned_async::nodes::{ModuleBindings, imported_callee_name};
use crate::typescript::rules::test_quality::test_calls::chain_of;
use crate::typescript::rules::writes::syntax::string_value;

const END_EVENTS: [&str; 2] = ["exit", "close"];
const LISTENERS: [&str; 5] = ["on", "once", "addListener", "prependListener", "prependOnceListener"];
const ESCAPING_PARENTS: [&str; 8] = [
    "ReturnStatement",
    "ArrowFunctionExpression",
    "Property",
    "ArrayExpression",
    "AssignmentExpression",
    "VariableDeclarator",
    "SpreadElement",
    "ExportSpecifier",
];

fn is_end_event<'v>(env: Env<'_, '_, 'v>, node: Option<Node<'v>>) -> bool {
    string_value(env.resolve_constant(node)).is_some_and(|value| END_EVENTS.contains(&value.as_str()))
}

fn inside_promise_executor(node: Node) -> bool {
    let Some(executor) = node.ancestors().find(|ancestor| is_function_node(*ancestor)) else {
        return false;
    };
    let Some(parent) = executor.parent().filter(|parent| parent.is("NewExpression")) else {
        return false;
    };
    let callee = parent.node("callee");
    callee.is_some_and(|callee| callee.is("Identifier") && callee.name().as_deref() == Some("Promise"))
        && parent.list("arguments").first().copied().flatten() == Some(executor)
}

fn listener_call(emitter: Node) -> Option<Node> {
    let member = emitter
        .parent()
        .filter(|member| member.is("MemberExpression") && member.node("object") == Some(emitter))?;
    let call = member
        .parent()
        .filter(|call| call.is("CallExpression") && call.node("callee") == Some(member))?;
    LISTENERS
        .contains(&member_name(member).unwrap_or_default().as_str())
        .then_some(call)
}

fn listens_for_end<'v>(env: Env<'_, '_, 'v>, emitter: Node<'v>) -> bool {
    let listeners = chain_of(listener_call(emitter), listener_call);
    listeners.into_iter().any(|call| {
        is_end_event(env, call.list("arguments").first().copied().flatten()) && inside_promise_executor(call)
    })
}

fn is_once_call<'v>(env: Env<'_, '_, 'v>, used: Node<'v>, events: &ModuleBindings) -> bool {
    let Some(call) = used.parent().filter(|call| call.is("CallExpression")) else {
        return false;
    };
    let arguments = call.list("arguments");
    arguments.first().copied().flatten() == Some(used)
        && call
            .node("callee")
            .and_then(|callee| imported_callee_name(callee, events))
            .as_deref()
            == Some("once")
        && is_end_event(env, arguments.get(1).copied().flatten())
}

fn escapes<'v>(env: Env<'_, '_, 'v>, used: Node<'v>, events: &ModuleBindings) -> bool {
    let Some(parent) = used.parent() else { return false };
    if parent.is("MemberExpression") && parent.node("object") == Some(used) {
        return member_name(parent).as_deref() == Some("kill");
    }
    if parent.is("CallExpression") || parent.is("NewExpression") {
        return parent.node("callee") != Some(used) && !is_once_call(env, used, events);
    }
    ESCAPING_PARENTS.contains(&parent.kind())
}

fn held_child<'v>(env: Env<'_, '_, 'v>, call: Node<'v>) -> Option<Vec<Node<'v>>> {
    let declarator = call
        .parent()
        .filter(|declarator| declarator.is("VariableDeclarator") && declarator.node("init") == Some(call))?;
    let id = declarator.node("id").filter(|id| id.is("Identifier"))?;
    let symbol = declared_symbol(env.scopes, id)?;
    let initializations: Vec<Node> = defs_of(env.scopes, symbol)
        .into_iter()
        .filter(|definition| definition.kind == DefKind::Variable)
        .map(|definition| definition.name)
        .collect();
    let references = variable_references(env, call, symbol);
    Some(
        references
            .into_iter()
            .map(|reference| reference.identifier)
            .filter(|identifier| !initializations.contains(identifier))
            .collect(),
    )
}

fn held_or_called<'v>(env: Env<'_, '_, 'v>, call: Node<'v>) -> Option<Vec<Node<'v>>> {
    if call.parent().is_some_and(|parent| parent.is("VariableDeclarator")) {
        held_child(env, call)
    } else {
        Some(vec![call])
    }
}

/// `waitsForChildEnd`: the child a call starts is only listened to for `exit` or `close` inside a promise executor.
pub fn waits_for_child_end<'v>(env: Env<'_, '_, 'v>, call: Node<'v>, events: &ModuleBindings) -> bool {
    let Some(uses) = held_or_called(env, call) else {
        return false;
    };
    if uses.iter().any(|used| escapes(env, *used, events)) {
        return false;
    }
    uses.iter()
        .any(|used| listens_for_end(env, *used) || is_once_call(env, *used, events))
}

fn is_awaited_value(node: Node) -> bool {
    let Some(parent) = node.parent() else { return false };
    parent.is("AwaitExpression")
        || (parent.is("MemberExpression")
            && parent.node("object") == Some(node)
            && member_name(parent).as_deref() == Some("then"))
}

/// `isAwaited`: the call, or the variable that holds it, is awaited or chained with `.then`.
pub fn is_awaited<'v>(env: Env<'_, '_, 'v>, call: Node<'v>) -> bool {
    if is_awaited_value(call) {
        return true;
    }
    let uses = if call.parent().is_some_and(|parent| parent.is("VariableDeclarator")) {
        held_child(env, call)
    } else {
        Some(Vec::new())
    };
    uses.unwrap_or_default().into_iter().any(is_awaited_value)
}
