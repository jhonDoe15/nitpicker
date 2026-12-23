//! Callbacks handed to something that does not wait for them: array iteration and timers.
use super::held::is_dropped;
use crate::typescript::rules::effects::callees::declarations::{callee_declaration, function_like, unwrapped};
use crate::typescript::rules::effects::flow::is_function_like;
use crate::typescript::rules::effects::views::At;
use crate::typescript::rules::typed::types::{Types, is_declaration_file};
use crate::typescript::types::tables::kind as k;

const IGNORING: [&str; 7] = ["forEach", "filter", "some", "every", "find", "findIndex", "findLast"];
const MAPPING: [&str; 2] = ["map", "flatMap"];
const TIMERS: [&str; 4] = ["setTimeout", "setInterval", "setImmediate", "queueMicrotask"];
const TIMER_OWNERS: [&str; 3] = ["window", "globalThis", "self"];

/// The function a value is: written in place, or the declaration a reference names.
pub fn function_of(types: &mut Types, value: &At) -> Option<At> {
    let value = unwrapped(value);
    if matches!(value.kind(), k::ARROW_FUNCTION | k::FUNCTION_EXPRESSION) {
        return Some(value);
    }
    let name = if value.is(k::PROPERTY_ACCESS_EXPRESSION) {
        value.child("name")?
    } else {
        value
    };
    let declaration = callee_declaration(types, &name)?;
    function_like(&declaration).filter(|_| !is_declaration_file(&declaration.path))
}

/// The values the function's own `return` statements give, or its expression body.
fn returned(function: &At) -> Vec<At> {
    let Some(body) = function.child("body") else {
        return Vec::new();
    };
    if !body.is(k::BLOCK) {
        return vec![body];
    }
    let mut found = Vec::new();
    let mut pending = vec![body];
    while let Some(node) = pending.pop() {
        if node.is(k::RETURN_STATEMENT) {
            found.extend(node.child("expression"));
        } else if !is_function_like(node.kind()) {
            pending.extend(node.children());
        }
    }
    found
}

/// Whether a call of the function gives a promise.
pub fn is_async(types: &mut Types, function: &At) -> bool {
    if function.table.has_modifier(function.index, k::ASYNC_KEYWORD) {
        return true;
    }
    function.child("asteriskToken").is_none()
        && returned(function)
            .iter()
            .any(|value| types.is_thenable_at(&value.handle()))
}

fn declared_by_platform(types: &mut Types, name: &At) -> bool {
    callee_declaration(types, name).is_none_or(|declaration| is_declaration_file(&declaration.path))
}

fn member(call: &At) -> Option<(At, String)> {
    let access = call
        .child("expression")
        .filter(|access| access.is(k::PROPERTY_ACCESS_EXPRESSION))?;
    let name = access.child("name")?;
    let text = name.text()?;
    Some((name, text))
}

/// The callback of an array iteration that drops the promises it returns.
fn iterated(types: &mut Types, call: &At) -> Option<At> {
    let (name, method) = member(call)?;
    let mapping = MAPPING.contains(&method.as_str());
    if !mapping && !IGNORING.contains(&method.as_str()) && method != "findLastIndex" {
        return None;
    }
    let declaration = callee_declaration(types, &name)?;
    if !types.file_origin(&declaration.path).default_library || (mapping && !is_dropped(types, call)) {
        return None;
    }
    let function = function_of(types, call.listed("arguments").first()?)?;
    is_async(types, &function).then_some(function)
}

fn timer_name(call: &At) -> Option<At> {
    let callee = call.child("expression")?;
    if callee.identifier().is_some_and(|name| TIMERS.contains(&name.as_str())) {
        return Some(callee);
    }
    let (name, method) = member(call)?;
    let owner = callee.child("expression")?.identifier()?;
    let global = TIMERS.contains(&method.as_str()) && TIMER_OWNERS.contains(&owner.as_str());
    (global || (owner == "process" && method == "nextTick")).then_some(name)
}

fn mentions(node: &At, names: &[String]) -> bool {
    let mut pending = vec![node.clone()];
    while let Some(node) = pending.pop() {
        if node.identifier().is_some_and(|name| names.contains(&name)) {
            return true;
        }
        pending.extend(node.children());
    }
    false
}

/// The executor's parameters and the names declared in it that reach them.
fn settlers(executor: &At) -> Vec<String> {
    let parameters = executor.listed("parameters");
    let mut names: Vec<String> = parameters
        .iter()
        .filter_map(|each| each.child("name")?.identifier())
        .collect();
    let mut pending: Vec<At> = executor.child("body").into_iter().collect();
    while let Some(node) = pending.pop() {
        let declares = matches!(node.kind(), k::VARIABLE_DECLARATION | k::FUNCTION_DECLARATION);
        let name = node
            .child("name")
            .and_then(|name| name.identifier())
            .filter(|_| declares);
        if let Some(name) = name.filter(|_| mentions(&node, &names)) {
            names.push(name);
        }
        pending.extend(node.children().into_iter().rev());
    }
    names
}

/// Whether the callback settles a `new Promise` the timer sits in, so the holder of the promise waits for it.
fn settles_a_promise(call: &At, callback: &At) -> bool {
    call.chain()
        .filter(|node| is_function_like(node.kind()))
        .any(|executor| {
            let made = executor.parent().filter(|parent| parent.is(k::NEW_EXPRESSION));
            let promise = made
                .and_then(|made| made.child("expression"))
                .and_then(|name| name.identifier());
            promise.as_deref() == Some("Promise") && mentions(callback, &settlers(&executor))
        })
}

pub struct Started {
    pub via: &'static str,
    pub waited: bool,
    pub task: Option<At>,
}

pub fn started(types: &mut Types, call: &At) -> Option<Started> {
    if let Some(task) = iterated(types, call) {
        return Some(Started {
            via: "callback",
            waited: false,
            task: Some(task),
        });
    }
    let name = timer_name(call)?;
    let callback = call.listed("arguments").into_iter().next()?;
    if !declared_by_platform(types, &name) || settles_a_promise(call, &callback) {
        return None;
    }
    let waited = !is_dropped(types, call);
    Some(Started {
        via: "timer",
        waited,
        task: function_of(types, &callback),
    })
}
