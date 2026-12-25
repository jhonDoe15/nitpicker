//! How a use of a resource inside a region runs past the end of the region. Ported from `detached-forms.mts`.
use crate::typescript::rules::runtime::catch_names::{declared_symbol, defs_of, keep_references};
use crate::typescript::rules::runtime::walk::name_of;
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::Node;

const TIMERS: &[&str] = &["setTimeout", "setInterval", "setImmediate", "queueMicrotask"];
const TIMER_OWNERS: &[&str] = &["globalThis", "window", "self", "global"];
const FIRST_DEFERRED_ARGUMENT: usize = 2;

#[derive(Clone, Copy, PartialEq)]
pub enum Message {
    Detached,
    Deferred,
    Unawaited,
    Returned,
}

/// A form of use: awaited when it has no message.
struct Form<'v> {
    message: Option<Message>,
    node: Node<'v>,
}

fn is_function_expression(node: Node) -> bool {
    matches!(node.kind(), "ArrowFunctionExpression" | "FunctionExpression")
}

fn owner_function(node: Node) -> Option<Node> {
    node.ancestors()
        .find(|ancestor| is_function_expression(*ancestor) || ancestor.is("FunctionDeclaration"))
}

fn is_timer(callee: Node) -> bool {
    if callee.is("Identifier") {
        return name_of(Some(callee)).is_some_and(|name| TIMERS.contains(&name.as_str()));
    }
    let Some(object) = callee
        .node("object")
        .filter(|object| callee.is("MemberExpression") && !callee.flag("computed") && object.is("Identifier"))
    else {
        return false;
    };
    let object = name_of(Some(object)).unwrap_or_default();
    let property = name_of(callee.node("property")).unwrap_or_default();
    (TIMER_OWNERS.contains(&object.as_str()) && TIMERS.contains(&property.as_str()))
        || (object == "process" && property == "nextTick")
}

fn is_deferred_argument(call: Node, child: Node) -> bool {
    call.list("arguments")
        .iter()
        .position(|argument| *argument == Some(child))
        .is_some_and(|index| is_function_expression(child) || index >= FIRST_DEFERRED_ARGUMENT)
}

fn is_async_function(node: Option<Node>) -> bool {
    node.is_some_and(|node| is_function_expression(node) && node.flag("async"))
}

fn is_async_call(scopes: &Scopes, call: Node) -> bool {
    let Some(callee) = call.node("callee") else {
        return false;
    };
    if is_async_function(Some(callee)) {
        return true;
    }
    if !callee.is("Identifier") {
        return false;
    }
    let definitions = scopes
        .variable_named(callee)
        .map(|variable| defs_of(scopes, variable))
        .unwrap_or_default();
    match definitions.first() {
        Some(definition) if definition.kind == DefKind::FunctionName => definition.node.flag("async"),
        Some(definition) if definition.kind == DefKind::Variable => is_async_function(definition.node.node("init")),
        _ => false,
    }
}

fn is_unread(scopes: &Scopes, declarator: Node) -> bool {
    let Some(variable) = declarator.node("id").and_then(|id| declared_symbol(scopes, id)) else {
        return false;
    };
    let declared: Vec<Node> = defs_of(scopes, variable)
        .into_iter()
        .map(|definition| definition.name)
        .collect();
    keep_references(scopes, variable, scopes.references_with_types(variable))
        .iter()
        .all(|reference| reference.write && !reference.read && declared.contains(&reference.identifier))
}

fn stored(scopes: &Scopes, parent: Option<Node>) -> Option<Message> {
    let parent = parent?;
    if parent.is("ReturnStatement") {
        return Some(Message::Returned);
    }
    (parent.is("VariableDeclarator")
        && parent.node("id").is_some_and(|id| id.is("Identifier"))
        && is_unread(scopes, parent))
    .then_some(Message::Unawaited)
}

fn call_form(scopes: &Scopes, call: Node, child: Node, direct: bool) -> Option<Message> {
    if call.node("callee").is_some_and(is_timer) && is_deferred_argument(call, child) {
        return Some(Message::Deferred);
    }
    if direct && is_async_call(scopes, call) {
        stored(scopes, call.parent())
    } else {
        None
    }
}

fn form_at<'v>(scopes: &Scopes, node: Node<'v>, child: Node, direct: bool) -> Option<Form<'v>> {
    if node.is("AwaitExpression") && direct {
        return Some(Form { message: None, node });
    }
    if node.is("UnaryExpression") && node.text("operator").as_deref() == Some("void") {
        return Some(Form {
            message: Some(Message::Detached),
            node,
        });
    }
    if !node.is("CallExpression") {
        return None;
    }
    call_form(scopes, node, child, direct).map(|message| Form {
        message: Some(message),
        node,
    })
}

fn settles_awaited_promise(outer: &[Node], region_function: Option<Node>) -> bool {
    let Some(executor) = outer.iter().find(|node| is_function_expression(**node)) else {
        return false;
    };
    let Some(promise) = executor.parent().filter(|promise| promise.is("NewExpression")) else {
        return false;
    };
    name_of(promise.node("callee")).as_deref() == Some("Promise")
        && promise.node("callee").is_some_and(|callee| callee.is("Identifier"))
        && promise.list("arguments").first().copied().flatten() == Some(*executor)
        && promise
            .parent()
            .is_some_and(|awaited| awaited.is("AwaitExpression") && owner_function(awaited) == region_function)
}

/// `detachedForm`: the node that starts a task past the end of `region` and what is wrong with it.
pub fn detached_form<'v>(scopes: &Scopes, identifier: Node<'v>, region: Node<'v>) -> Option<(Message, Node<'v>)> {
    let region_function = owner_function(region);
    let chain: Vec<Node> = identifier.ancestors().collect();
    let path = match chain.iter().position(|node| *node == region) {
        Some(end) => &chain[..end],
        None => &chain[..],
    };
    for (index, node) in path.iter().enumerate() {
        let child = if index == 0 { identifier } else { path[index - 1] };
        let direct = owner_function(*node) == region_function;
        let form = form_at(scopes, *node, child, direct);
        if form
            .as_ref()
            .is_some_and(|form| form.message == Some(Message::Deferred))
            && settles_awaited_promise(&path[index + 1..], region_function)
        {
            return None;
        }
        if let Some(form) = form {
            return form.message.map(|message| (message, form.node));
        }
    }
    None
}
