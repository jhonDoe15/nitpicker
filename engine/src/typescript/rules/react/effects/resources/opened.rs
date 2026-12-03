//! The resources an effect body opens and never closes: `new WebSocket(...)` and the like, and position watches.
use super::{global_name, is_unbound};
use crate::typescript::rules::react::effects::declared_variables;
use crate::typescript::rules::react::{own_nodes, references_of};
use crate::typescript::rules::support::scope::{Reference, Scopes};
use crate::typescript::rules::support::view::Node;
use oxc_semantic::SymbolId;
use regex::Regex;
use std::sync::LazyLock;

const CLOSING_METHODS: [&str; 3] = ["close", "terminate", "disconnect"];
const OBJECT_FUNCTIONS: [&str; 11] = [
    "constructor", "__defineGetter__", "__defineSetter__", "hasOwnProperty", "__lookupGetter__", "__lookupSetter__", "isPrototypeOf",
    "propertyIsEnumerable", "toString", "valueOf", "toLocaleString",
];

static WATCH_POSITION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(?:(?:window|globalThis|self)\.)?navigator\.geolocation\.watchPosition$").expect("pattern"));

pub struct Leak<'s> {
    pub node: Node<'s>,
    pub resource: String,
    pub close: String,
}

/// `closersByResource[resource]`, a plain object: the names of `Object.prototype` read through it as well.
fn closer_of(resource: &str) -> Option<String> {
    let closer = match resource {
        "WebSocket" | "EventSource" | "BroadcastChannel" => "close",
        "Worker" => "terminate",
        "SharedWorker" => "port.close",
        "MutationObserver" | "PerformanceObserver" | "ReportingObserver" => "disconnect",
        "__proto__" => "[object Object]",
        "constructor" => "function Object() { [native code] }",
        other if OBJECT_FUNCTIONS.contains(&other) => return Some(format!("function {other}() {{ [native code] }}")),
        _ => return None,
    };
    Some(closer.to_string())
}

/// `reference.init`: the write of a declaration's initializer.
fn is_init(reference: &Reference) -> bool {
    reference.identifier.parent().is_some_and(|parent| parent.is("VariableDeclarator") && parent.node("id") == Some(reference.identifier))
}

/// `memberNamesAbove`: the names of the plain members read off the node, `''` for any other member.
fn member_names_above(node: Node) -> Option<Vec<String>> {
    let mut names = Vec::new();
    let mut current = node;
    while let Some(member) = current.parent().filter(|parent| parent.is("MemberExpression") && parent.node("object") == Some(current)) {
        let property = member.node("property").filter(|property| !member.flag("computed") && property.is("Identifier"));
        names.push(property.and_then(|property| property.name()).map(|name| name.into_owned()).unwrap_or_default());
        current = member;
    }
    (!names.is_empty()).then_some(names)
}

fn stays_open(scopes: &Scopes, handle: SymbolId) -> bool {
    references_of(scopes, handle).iter().filter(|reference| !is_init(reference)).all(|reference| {
        member_names_above(reference.identifier).is_some_and(|names| !names.iter().any(|name| name.is_empty() || CLOSING_METHODS.contains(&name.as_str())))
    })
}

fn declared_handle(scopes: &Scopes, node: Node) -> Option<SymbolId> {
    let declarator = node.parent().filter(|parent| parent.is("VariableDeclarator") && parent.node("init") == Some(node))?;
    if !declarator.node("id").is_some_and(|id| id.is("Identifier")) {
        return None;
    }
    declared_variables(scopes, declarator).into_iter().next()
}

fn is_dropped_chain(node: Node) -> bool {
    if node.parent().is_some_and(|parent| parent.is("ExpressionStatement")) {
        return true;
    }
    let Some(names) = member_names_above(node) else { return false };
    if names.iter().any(|name| CLOSING_METHODS.contains(&name.as_str())) {
        return false;
    }
    let member = (0..names.len()).try_fold(node, |current, _| current.parent());
    let call = member.and_then(|member| member.parent().filter(|call| call.is("CallExpression") && call.node("callee") == Some(member)));
    call.and_then(|call| call.parent()).is_some_and(|statement| statement.is("ExpressionStatement"))
}

fn never_closed(scopes: &Scopes, node: Node) -> bool {
    match declared_handle(scopes, node) {
        Some(handle) => stays_open(scopes, handle),
        None => is_dropped_chain(node),
    }
}

fn opened_resource<'s>(scopes: &Scopes<'_, 's>, node: Node<'s>) -> Option<Leak<'s>> {
    if !node.is("NewExpression") {
        return None;
    }
    let resource = global_name(scopes, node.node("callee")?)?;
    let closer = closer_of(&resource)?;
    never_closed(scopes, node).then(|| Leak { node, resource: format!("new {resource}(...)"), close: format!("handle.{closer}()") })
}

fn is_shadowed(scopes: &Scopes, callee: Node) -> bool {
    let mut root = callee;
    while root.is("MemberExpression") {
        let Some(object) = root.node("object") else { return true };
        root = object;
    }
    !root.is("Identifier") || !is_unbound(scopes, root)
}

fn watched_position<'s>(scopes: &Scopes<'_, 's>, text: &str, node: Node<'s>) -> Option<Leak<'s>> {
    let callee = node.node("callee").filter(|_| node.is("CallExpression"))?;
    let plain = text[callee.start() as usize..callee.end() as usize].replace("?.", ".").replace('!', "");
    if !WATCH_POSITION.is_match(&plain) || is_shadowed(scopes, callee) {
        return None;
    }
    let outer = node.parent().filter(|parent| parent.is("ChainExpression")).unwrap_or(node);
    let dropped = match declared_handle(scopes, outer) {
        None => outer.parent().is_some_and(|parent| parent.is("ExpressionStatement")),
        Some(handle) => references_of(scopes, handle).iter().all(is_init),
    };
    dropped.then(|| Leak {
        node,
        resource: "navigator.geolocation.watchPosition(...)".into(),
        close: "navigator.geolocation.clearWatch(id)".into(),
    })
}

/// `leakedResources`: what the body, outside nested functions, opens and never closes.
pub fn leaked_resources<'s>(scopes: &Scopes<'_, 's>, text: &str, body: Node<'s>) -> Vec<Leak<'s>> {
    own_nodes(body).into_iter().filter_map(|node| opened_resource(scopes, node).or_else(|| watched_position(scopes, text, node))).collect()
}
