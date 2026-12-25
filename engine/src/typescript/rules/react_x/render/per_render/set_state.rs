//! `react-x/set-state-in-render`: a `useState` setter called unconditionally while a component or hook renders.
use super::super::components::is_component_or_hook_like;
use super::super::{is_function, is_identifier, text_of};
use super::{callee, is_use_state_call, resolve_origin};
use crate::typescript::rules::Context;
use crate::typescript::rules::react_x::callee_name;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::static_value::{Js, static_value};
use crate::typescript::rules::support::view::Node;

pub const RULE: &str = "react-x/set-state-in-render";

const CONDITIONALS: [&str; 5] = [
    "IfStatement",
    "ConditionalExpression",
    "LogicalExpression",
    "SwitchStatement",
    "SwitchCase",
];

#[derive(PartialEq)]
enum Kind {
    Component,
    Other,
}

/// `isIdFromUseStateCall`: the name comes from a `useState` call, at that place of its array pattern if it has one.
fn from_use_state(scopes: &Scopes, id: Node, at: Option<usize>) -> bool {
    let Some(init) = resolve_origin(scopes, id).filter(|init| is_use_state_call(*init)) else {
        return false;
    };
    let Some(pattern) = init
        .parent()
        .and_then(|parent| parent.node("id"))
        .filter(|pattern| pattern.is("ArrayPattern"))
    else {
        return true;
    };
    let name = id.name();
    let index = pattern
        .list("elements")
        .into_iter()
        .position(|element| element.is_some_and(|element| is_identifier(element, name.as_deref())));
    at.is_some() && index == at
}

fn is_one(scopes: &Scopes, node: Node) -> bool {
    static_value(scopes, node) == Some(Js::Num(1.0))
}

fn named_object(member: Node) -> Option<Node> {
    member.node("object").filter(|object| object.name().is_some())
}

/// `isSetStateCall`.
fn is_set_state_call(scopes: &Scopes, call: Node) -> bool {
    let Some(callee) = callee(call) else { return false };
    match callee.kind() {
        "CallExpression" => {
            let Some(object) = super::callee(callee)
                .filter(|inner| inner.is("MemberExpression"))
                .and_then(named_object)
            else {
                return false;
            };
            let Some(index) = callee.nodes("arguments").into_iter().next() else {
                return false;
            };
            callee_name(callee).as_deref() == Some("at")
                && from_use_state(scopes, object, None)
                && is_one(scopes, index)
        }
        "Identifier" => from_use_state(scopes, callee, Some(1)),
        "MemberExpression" => {
            let Some(object) = named_object(callee) else {
                return false;
            };
            from_use_state(scopes, object, Some(1))
                && callee.node("property").is_some_and(|property| is_one(scopes, property))
        }
        _ => false,
    }
}

/// `getFunctionKind`, where only components and hooks matter.
fn kind(function: Node) -> Kind {
    if is_component_or_hook_like(function) {
        Kind::Component
    } else {
        Kind::Other
    }
}

fn between(node: Node, component: Node, test: impl Fn(Node) -> bool) -> bool {
    node.ancestors().take_while(|ancestor| *ancestor != component).any(test)
}

fn is_early_return(statement: Node, component: Node) -> bool {
    let Some(body) = component.node("body").filter(|body| body.is("BlockStatement")) else {
        return false;
    };
    let Some(top) = std::iter::once(statement)
        .chain(statement.ancestors())
        .find(|node| node.parent() == Some(body))
    else {
        return false;
    };
    let statements = body.nodes("body");
    statements
        .iter()
        .position(|each| *each == top)
        .is_some_and(|index| index + 1 < statements.len())
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let mut entries: Vec<(Kind, Node)> = Vec::new();
    let mut open: Vec<Node> = Vec::new();
    let mut component: Option<Node> = None;
    let mut early = false;
    let mut found = Vec::new();
    for node in view.nodes() {
        while let Some(last) = open
            .last()
            .copied()
            .filter(|last| !node.ancestors().any(|ancestor| ancestor == *last))
        {
            open.pop();
            if entries
                .last()
                .is_some_and(|(kind, entry)| *kind == Kind::Component && component == Some(*entry) && *entry == last)
            {
                component = None;
                early = false;
            }
            entries.pop();
        }
        if is_function(node) {
            let kind = kind(node);
            if kind == Kind::Component {
                component = Some(node);
                early = false;
            }
            entries.push((kind, node));
            open.push(node);
            continue;
        }
        let Some(current) = component else { continue };
        if node.is("ReturnStatement")
            && entries.last().is_some_and(|(_, entry)| *entry == current)
            && is_early_return(node, current)
        {
            early = true;
        }
        if node.is("CallExpression")
            && !early
            && is_set_state_call(scopes, node)
            && !between(node, current, is_function)
            && !between(node, current, |ancestor| CONDITIONALS.contains(&ancestor.kind()))
        {
            found.push(node);
        }
    }
    for call in found {
        let name = callee(call).map(|callee| text_of(context, callee)).unwrap_or_default();
        let message = format!(
            "Do not call the 'set' function '{name}' unconditionally during render. This will trigger an infinite render loop."
        );
        context.report_range(RULE, call.start(), Some(call.end()), message);
    }
}
