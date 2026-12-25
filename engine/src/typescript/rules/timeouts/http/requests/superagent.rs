//! `forms/superagent.mts`: a superagent request that the function sends without a limit. A request that is returned or
//! handed on is left alone, because the receiver can still add one.
use crate::typescript::rules::module_values::{Bindings, imported_function};
use crate::typescript::rules::security_values::{member_name, variable_of};
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::timeouts::config::{Config, config_state, is_absent};

#[derive(Clone, Copy, PartialEq)]
enum Fate {
    Limited,
    PassedOn,
    Sent,
}

enum Next<'s> {
    Fate(Fate),
    Requests(Vec<Node<'s>>),
}

const METHODS: [&str; 7] = ["get", "post", "put", "patch", "delete", "del", "head"];
const LIMITS: [&str; 3] = ["response", "deadline", "upload"];

fn unwrapped_outward(mut node: Node) -> Node {
    while let Some(parent) = node.parent().filter(|parent| {
        matches!(
            parent.kind(),
            "TSAsExpression" | "TSNonNullExpression" | "TSSatisfiesExpression"
        )
    }) {
        node = parent;
    }
    node
}

fn has_limit<'s>(scopes: &Scopes<'_, 's>, call: Node<'s>) -> bool {
    let limit = call.list("arguments").first().copied().flatten();
    !is_absent(scopes, limit) && config_state(scopes, limit, &LIMITS) != Config::Missing
}

fn called_on(request: Node) -> Option<(Node, Option<String>)> {
    let member = request
        .parent()
        .filter(|member| member.is("MemberExpression") && member.node("object") == Some(request))?;
    let call = member
        .parent()
        .filter(|call| call.is("CallExpression") && call.node("callee") == Some(member))?;
    Some((call, member_name(member)))
}

fn step_of<'s>(scopes: &Scopes<'_, 's>, call: Node<'s>, name: Option<&str>) -> Option<Fate> {
    match name {
        Some("timeout") => has_limit(scopes, call).then_some(Fate::Limited),
        Some("use") => Some(Fate::PassedOn),
        Some("then" | "end" | "catch") => Some(Fate::Sent),
        _ => None,
    }
}

fn uses_of<'s>(scopes: &Scopes<'_, 's>, id: Node<'s>) -> Vec<Node<'s>> {
    let references = variable_of(scopes, id)
        .map(|variable| scopes.references(variable))
        .unwrap_or_default();
    references
        .into_iter()
        .map(|reference| reference.identifier)
        .filter(|identifier| !is_declared_here(*identifier))
        .collect()
}

fn is_declared_here(identifier: Node) -> bool {
    identifier
        .parent()
        .is_some_and(|parent| parent.is("VariableDeclarator") && parent.node("id") == Some(identifier))
}

fn end_of<'s>(scopes: &Scopes<'_, 's>, request: Node<'s>) -> Next<'s> {
    let Some(parent) = request.parent() else {
        return Next::Fate(Fate::PassedOn);
    };
    let id = parent
        .node("id")
        .filter(|id| parent.is("VariableDeclarator") && id.is("Identifier"));
    match (parent.kind(), id) {
        ("AwaitExpression", _) => Next::Fate(Fate::Sent),
        ("ExpressionStatement", _) => Next::Requests(Vec::new()),
        (_, Some(id)) => Next::Requests(uses_of(scopes, id)),
        _ => Next::Fate(Fate::PassedOn),
    }
}

fn next_of<'s>(scopes: &Scopes<'_, 's>, node: Node<'s>) -> Next<'s> {
    let request = unwrapped_outward(node);
    let Some((call, name)) = called_on(request) else {
        return end_of(scopes, request);
    };
    step_of(scopes, call, name.as_deref()).map_or_else(|| Next::Requests(vec![call]), Next::Fate)
}

fn fate_of<'s>(scopes: &Scopes<'_, 's>, start: Node<'s>) -> Option<Fate> {
    let (mut pending, mut fates, mut at) = (vec![start], Vec::new(), 0);
    while let Some(request) = pending.get(at).copied() {
        at += 1;
        match next_of(scopes, request) {
            Next::Fate(fate) => fates.push(fate),
            Next::Requests(requests) => {
                for request in requests {
                    if !pending.contains(&request) {
                        pending.push(request);
                    }
                }
            }
        }
    }
    [Fate::Limited, Fate::PassedOn, Fate::Sent]
        .into_iter()
        .find(|fate| fates.contains(fate))
}

pub fn unlimited_superagent<'s>(scopes: &Scopes<'_, 's>, bindings: &Bindings, node: Node<'s>) -> Option<String> {
    let method = imported_function(scopes, node.node("callee")?, bindings)
        .filter(|method| METHODS.contains(&method.as_str()))?;
    (fate_of(scopes, node) == Some(Fate::Sent)).then(|| format!("superagent.{method}()"))
}
