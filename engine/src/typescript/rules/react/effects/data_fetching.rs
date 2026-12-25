//! `react-no-effect-data-fetching`: a request sent from an effect (or from a function the effect starts), and a
//! state setter called after `await` or in a promise callback of an effect that sends no request.
use super::{argument, called_by, callee_name, declared_variables};
use crate::typescript::rules::Context;
use crate::typescript::rules::react::{enclosing_function, is_effect_callback, name_of, references_of};
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use std::collections::HashMap;

const RULE: &str = "react-no-effect-data-fetching";
const FETCH_IN_EFFECT: &str = "Do not fetch data in `useEffect`: it races and caches nothing. Use `useQuery` or a route loader. An exception fits only when this request is not data for rendering (an analytics beacon).";
const ASYNC_IN_EFFECT: &str = "Do not load state asynchronously in `useEffect` (a state setter after `await` or in a `.then` callback): it races the render and nothing caches the result. Load data with `useQuery` or a route loader; run an action (a save, a clipboard write) in the event handler that causes it; redirect by rendering `<Navigate />`. An exception fits only when this effect only synchronizes with an external system.";
const REQUEST_FUNCTIONS: [&str; 3] = ["fetch", "axios", "ky"];
const REQUEST_LIBRARIES: [&str; 2] = ["axios", "ky"];
const GLOBAL_OBJECTS: [&str; 3] = ["window", "globalThis", "self"];
const TIMER_FUNCTIONS: [&str; 3] = ["setTimeout", "setInterval", "requestAnimationFrame"];
const PROMISE_CALLBACKS: [&str; 3] = ["then", "catch", "finally"];
const MAX_OWNERS: usize = 8;

fn is_named(node: Option<Node>, names: &[&str]) -> bool {
    name_of(node).is_some_and(|name| names.contains(&name.as_str()))
}

fn is_member_request(callee: Node) -> bool {
    let Some(object) = callee
        .node("object")
        .filter(|object| callee.is("MemberExpression") && object.is("Identifier"))
    else {
        return false;
    };
    let global_fetch = is_named(Some(object), &GLOBAL_OBJECTS)
        && !callee.flag("computed")
        && name_of(callee.node("property")).as_deref() == Some("fetch");
    is_named(Some(object), &REQUEST_LIBRARIES) || global_fetch
}

fn sends_request(node: Node) -> bool {
    let Some(callee) = node.node("callee") else {
        return false;
    };
    if node.is("NewExpression") {
        return callee.is("Identifier") && callee.name().as_deref() == Some("XMLHttpRequest");
    }
    (callee.is("Identifier") && is_named(Some(callee), &REQUEST_FUNCTIONS)) || is_member_request(callee)
}

fn is_timer_callback(function: Node) -> bool {
    let Some(call) = function.parent().filter(|call| call.is("CallExpression")) else {
        return false;
    };
    argument(call, 0) == Some(function)
        && call
            .node("callee")
            .and_then(callee_name)
            .is_some_and(|name| TIMER_FUNCTIONS.contains(&name.as_str()))
}

fn is_promise_callback(function: Node) -> bool {
    let Some(call) = function.parent().filter(|call| call.is("CallExpression")) else {
        return false;
    };
    let Some(callee) = call.node("callee").filter(|callee| callee.is("MemberExpression")) else {
        return false;
    };
    call.nodes("arguments").contains(&function)
        && callee_name(callee).is_some_and(|name| PROMISE_CALLBACKS.contains(&name.as_str()))
}

/// `directCallsOf`: the calls of the function itself, or of the name it is declared under.
fn direct_calls<'s>(scopes: &Scopes<'_, 's>, function: Node<'s>) -> Vec<Node<'s>> {
    let parent = function.parent();
    if let Some(call) = parent.filter(|parent| parent.is("CallExpression") && parent.node("callee") == Some(function)) {
        return vec![call];
    }
    let symbols = if function.is("FunctionDeclaration") {
        function
            .node("id")
            .and_then(|id| scopes.variable_named(id))
            .into_iter()
            .collect()
    } else {
        match parent.filter(|parent| parent.is("VariableDeclarator") && parent.node("init") == Some(function)) {
            Some(declarator) => declared_variables(scopes, declarator),
            None => Vec::new(),
        }
    };
    symbols
        .into_iter()
        .flat_map(|symbol| references_of(scopes, symbol))
        .filter_map(|reference| called_by(reference.identifier))
        .collect()
}

fn starting_function<'s>(scopes: &Scopes<'_, 's>, function: Node<'s>) -> Option<Node<'s>> {
    let outer = enclosing_function(function)?;
    if is_timer_callback(function) || is_promise_callback(function) {
        return Some(outer);
    }
    direct_calls(scopes, function)
        .into_iter()
        .any(|call| enclosing_function(call) == Some(outer))
        .then_some(outer)
}

/// `ownerChain`: the functions from the node's own up to the effect callback that starts them, or none.
fn owner_chain<'s>(scopes: &Scopes<'_, 's>, node: Node<'s>) -> Vec<Node<'s>> {
    let mut chain = vec![enclosing_function(node)];
    let mut index = 0;
    while let Some(Some(function)) = chain.get(index).copied() {
        if is_effect_callback(scopes, function) {
            break;
        }
        if chain.len() > MAX_OWNERS {
            return Vec::new();
        }
        chain.push(starting_function(scopes, function));
        index += 1;
    }
    match chain.last().copied().flatten() {
        Some(effect) if is_effect_callback(scopes, effect) => chain.into_iter().flatten().collect(),
        _ => Vec::new(),
    }
}

fn is_state_setter(node: Option<Node>) -> bool {
    node.filter(|node| node.is("Identifier"))
        .and_then(|node| node.name())
        .is_some_and(|name| {
            name.strip_prefix("set")
                .and_then(|rest| rest.chars().next())
                .is_some_and(|first| first.is_ascii_uppercase())
        })
}

#[derive(Default)]
struct Entry<'s> {
    requested: bool,
    first_async: Option<Node<'s>>,
}

#[derive(Default)]
struct State<'s> {
    awaits_in: HashMap<u32, Vec<Node<'s>>>,
    setter_calls: Vec<(Vec<Node<'s>>, Node<'s>)>,
    effects: Vec<(Node<'s>, Entry<'s>)>,
}

impl<'s> State<'s> {
    fn entry(&mut self, effect: Node<'s>) -> &mut Entry<'s> {
        let at = match self.effects.iter().position(|(known, _)| *known == effect) {
            Some(at) => at,
            None => {
                self.effects.push((effect, Entry::default()));
                self.effects.len() - 1
            }
        };
        &mut self.effects[at].1
    }

    fn record_async(&mut self, chain: &[Node<'s>], origin: Node<'s>) {
        let Some(effect) = chain.last().copied() else { return };
        let entry = self.entry(effect);
        if entry.first_async.is_none_or(|first| origin.start() < first.start()) {
            entry.first_async = Some(origin);
        }
    }

    fn async_origin(&self, chain: &[Node<'s>], anchor: Node<'s>) -> Option<Node<'s>> {
        for (index, function) in chain.iter().enumerate() {
            let before = if index == 0 { anchor } else { chain[index - 1] };
            let awaited = self
                .awaits_in
                .get(&function.index)
                .and_then(|awaits| awaits.iter().find(|node| node.start() < before.end()));
            if let Some(awaited) = awaited {
                return Some(*awaited);
            }
            if is_promise_callback(*function) {
                let call = function.parent().filter(|call| call.is("CallExpression"))?;
                return call
                    .node("callee")
                    .filter(|callee| callee.is("MemberExpression"))
                    .and_then(|callee| callee.node("object"));
            }
        }
        None
    }
}

fn check_setter_use<'s>(state: &mut State<'s>, chain: &[Node<'s>], node: Node<'s>) {
    let callee = node.node("callee");
    if is_state_setter(callee) {
        state.setter_calls.push((chain.to_vec(), node));
    }
    let Some(callee) = callee else { return };
    let promised = callee_name(callee).is_some_and(|name| PROMISE_CALLBACKS.contains(&name.as_str()));
    if promised && node.list("arguments").into_iter().any(is_state_setter) && callee.is("MemberExpression") {
        if let Some(object) = callee.node("object") {
            state.record_async(chain, object);
        }
    }
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let mut state = State::default();
    let mut fetches = Vec::new();
    for node in view.nodes() {
        match node.kind() {
            "CallExpression" | "NewExpression" => {
                let chain = owner_chain(scopes, node);
                let Some(effect) = chain.last().copied() else { continue };
                if sends_request(node) {
                    state.entry(effect).requested = true;
                    fetches.push(node);
                } else if node.is("CallExpression") {
                    check_setter_use(&mut state, &chain, node);
                }
            }
            "AwaitExpression" => {
                if let Some(function) = enclosing_function(node) {
                    state.awaits_in.entry(function.index).or_default().push(node);
                }
            }
            _ => {}
        }
    }
    let setter_calls = std::mem::take(&mut state.setter_calls);
    for (chain, anchor) in setter_calls {
        if let Some(origin) = state.async_origin(&chain, anchor) {
            state.record_async(&chain, origin);
        }
    }
    for node in fetches {
        context.report_range(RULE, node.start(), Some(node.end()), FETCH_IN_EFFECT.into());
    }
    for (_, entry) in state.effects {
        if let Some(origin) = entry.first_async.filter(|_| !entry.requested) {
            context.report_range(RULE, origin.start(), Some(origin.end()), ASYNC_IN_EFFECT.into());
        }
    }
}
