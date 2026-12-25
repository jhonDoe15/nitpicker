//! `operation-lifetime.mts`: whether an operation is given, closes over or is cleaned up with a cancellation.
use super::entries::settlement_chain;
use super::syntax::{global_member_call, nodes_in};
use crate::typescript::rules::fan_out::resolve::Env;
use crate::typescript::rules::security_values::{is_function_node, member_name, unwrapped};
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::timeouts::config::{Config, config_state, constant_of, resolve_function};
use regex::Regex;
use std::collections::HashSet;
use std::sync::LazyLock;

const SIGNAL_KEYS: [&str; 3] = ["signal", "abortSignal", "cancelToken"];
const SIGNAL_FACTORIES: [&str; 3] = ["timeout", "any", "abort"];
const CLEANUP_METHODS: [&str; 6] = ["abort", "cancel", "destroy", "kill", "terminate", "dispose"];
const HANDLE_TYPES: [&str; 3] = ["Identifier", "MemberExpression", "ThisExpression"];

static SIGNAL_NAME: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new("^(?:signal|controller|abortController|cancelToken|[a-z][A-Za-z0-9_]*Signal)$").expect("signal name")
});
static OPTIONS_NAME: LazyLock<Regex> =
    LazyLock::new(|| Regex::new("^(?:options?|opts?|init|settings)$").expect("options name"));

/// A race: its call, the entries that are its timeouts.
pub struct Race<'v> {
    pub node: Node<'v>,
    pub timeouts: Vec<Node<'v>>,
}

fn owns_lifetime<'v>(env: Env<'_, '_, 'v>, argument: Node<'v>) -> bool {
    let Some(target) = constant_of(env.scopes, Some(argument)) else {
        return false;
    };
    match target.kind() {
        "SpreadElement" => true,
        "ObjectExpression" => config_state(env.scopes, Some(argument), &SIGNAL_KEYS) != Config::Missing,
        "Identifier" => target
            .name()
            .is_some_and(|name| SIGNAL_NAME.is_match(&name) || OPTIONS_NAME.is_match(&name)),
        "MemberExpression" => SIGNAL_NAME.is_match(&member_name(target).unwrap_or_default()),
        "CallExpression" => SIGNAL_FACTORIES
            .iter()
            .any(|name| global_member_call(env, Some(target), &format!("AbortSignal.{name}"))),
        _ => false,
    }
}

/// `passesLifetimeOwner`.
pub fn passes_lifetime_owner<'v>(env: Env<'_, '_, 'v>, call: Node<'v>) -> bool {
    call.nodes("arguments")
        .into_iter()
        .any(|argument| owns_lifetime(env, argument))
}

fn parameter_identifiers<'v>(function: Node<'v>) -> Vec<Node<'v>> {
    let mut found = Vec::new();
    for param in function.nodes("params") {
        let inner = if param.is("AssignmentPattern") {
            param.node("left")
        } else {
            Some(param)
        };
        let Some(inner) = inner else { continue };
        if inner.is("ObjectPattern") {
            found.extend(
                inner
                    .nodes("properties")
                    .into_iter()
                    .filter_map(|property| property.node(if property.is("Property") { "key" } else { "argument" })),
            );
        } else {
            found.push(inner);
        }
    }
    found
}

fn typed_as_signal(env: Env, parameter: Node) -> bool {
    parameter.node("typeAnnotation").is_some()
        && env.source[parameter.start() as usize..parameter.end() as usize].contains("AbortSignal")
}

/// `signalParameterOf`: the name of the parameter of the function a callee names that takes a signal.
pub fn signal_parameter_of<'v>(env: Env<'_, '_, 'v>, callee: Node<'v>) -> Option<String> {
    let function = resolve_function(env.scopes, Some(unwrapped(callee)))?;
    let named = parameter_identifiers(function).into_iter().find(|identifier| {
        identifier.is("Identifier")
            && (identifier.name().is_some_and(|name| SIGNAL_NAME.is_match(&name)) || typed_as_signal(env, *identifier))
    })?;
    named.name().map(|name| name.into_owned())
}

/// `closesOverSignal`: the function the callee names reads a signal it does not take as a parameter.
pub fn closes_over_signal<'v>(env: Env<'_, '_, 'v>, callee: Node<'v>) -> bool {
    let Some(function) = resolve_function(env.scopes, Some(unwrapped(callee))) else {
        return false;
    };
    let own: HashSet<String> = parameter_identifiers(function)
        .into_iter()
        .filter_map(|identifier| identifier.name().map(|name| name.into_owned()))
        .collect();
    nodes_in(function.node("body")).into_iter().any(|node| {
        node.is("Identifier")
            && node
                .name()
                .is_some_and(|name| SIGNAL_NAME.is_match(&name) && !own.contains(name.as_ref()))
    })
}

fn text_of<'e>(env: Env<'e, '_, '_>, node: Node) -> &'e str {
    let node = unwrapped(node);
    &env.source[node.start() as usize..node.end() as usize]
}

fn operation_handles<'e>(env: Env<'e, '_, '_>, call: Node) -> HashSet<&'e str> {
    let callee = call.node("callee").map(unwrapped);
    let receiver = callee
        .filter(|callee| callee.is("MemberExpression"))
        .and_then(|callee| callee.node("object"));
    let handles = receiver.into_iter().chain(call.nodes("arguments"));
    handles
        .filter(|node| HANDLE_TYPES.contains(&unwrapped(*node).kind()))
        .map(|node| text_of(env, node))
        .collect()
}

fn within(node: Node, root: Option<Node>) -> bool {
    root.is_some_and(|root| node == root || node.ancestors().any(|ancestor| ancestor == root))
}

fn in_timeout_path(cleanup: Node, race: &Race) -> bool {
    if race.timeouts.iter().any(|entry| within(cleanup, Some(*entry))) {
        return true;
    }
    let tries = race
        .node
        .ancestors()
        .filter(|ancestor| ancestor.is("TryStatement") && within(race.node, ancestor.node("block")));
    let recovers = tries
        .into_iter()
        .any(|owner| within(cleanup, owner.node("handler")) || within(cleanup, owner.node("finalizer")));
    recovers
        || settlement_chain(race.node).into_iter().any(|link| {
            link.nodes("arguments")
                .into_iter()
                .any(|argument| within(cleanup, Some(argument)))
        })
}

/// `cleansUp`: the function that holds the race aborts, cancels or destroys the operation's handle, or does it in
/// the timeout path.
pub fn cleans_up<'v>(env: Env<'_, '_, 'v>, call: Node<'v>, race: &Race<'v>) -> bool {
    let owner = race.node.ancestors().find(|ancestor| is_function_node(*ancestor));
    let handles = operation_handles(env, call);
    let root = owner
        .and_then(|owner| owner.node("body"))
        .unwrap_or_else(|| race.node.view.program());
    nodes_in(Some(root)).into_iter().any(|inner| {
        let callee = inner
            .node("callee")
            .filter(|_| inner.is("CallExpression"))
            .map(unwrapped);
        let Some(callee) = callee.filter(|callee| callee.is("MemberExpression")) else {
            return false;
        };
        let cleanup = member_name(callee).is_some_and(|name| CLEANUP_METHODS.contains(&name.as_str()));
        cleanup
            && (callee
                .node("object")
                .is_some_and(|object| handles.contains(text_of(env, object)))
                || in_timeout_path(inner, race))
    })
}
