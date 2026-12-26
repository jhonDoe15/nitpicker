//! Ported from `elsewhere/calls.mts`: what a call does with the values it gets, by its name and its place.
use crate::typescript::rules::effects::flow::is_function_like;
use crate::typescript::rules::effects::views::At;
use crate::typescript::rules::typed::types::Types;
use crate::typescript::types::tables::kind as k;

const STARTS: [&str; 10] = [
    "boot",
    "bootstrap",
    "connect",
    "launch",
    "listen",
    "login",
    "schedule",
    "serve",
    "start",
    "watch",
];
const TAKES_IN: [&str; 10] = [
    "addEventListener",
    "addListener",
    "install",
    "mount",
    "on",
    "once",
    "register",
    "setInterval",
    "subscribe",
    "use",
];
const MAKES: [&str; 8] = ["build", "create", "init", "initialize", "make", "new", "open", "setup"];
const KEEPS: [&str; 15] = [
    "add", "append", "assign", "attach", "bind", "enqueue", "getOr", "keep", "manage", "provide", "push", "register",
    "set", "track", "unshift",
];
const GETS_OR_KEEPS: [&str; 1] = ["getOr"];
const KEEPS_RESULT: [&str; 11] = [
    "cache",
    "get",
    "memo",
    "memoize",
    "once",
    "remember",
    "scoped",
    "share",
    "shared",
    "singleton",
    "wrap",
];
const RUNS_AT_ONCE: [&str; 12] = [
    "every",
    "filter",
    "find",
    "findIndex",
    "flatMap",
    "forEach",
    "from",
    "map",
    "reduce",
    "some",
    "sort",
    "toSorted",
];
const KEEPS_OR_DROPS: [u32; 5] = [
    k::VARIABLE_DECLARATION,
    k::PROPERTY_DECLARATION,
    k::BINARY_EXPRESSION,
    k::VOID_EXPRESSION,
    k::EXPRESSION_STATEMENT,
];

/// Whether the name is one of the words, or starts with one that a new word follows.
pub fn begins_with(name: &str, words: &[&str]) -> bool {
    words.iter().any(|word| {
        name.strip_prefix(word)
            .is_some_and(|rest| !rest.starts_with(|next: char| next.is_ascii_lowercase()))
    })
}

pub fn is_child(parent: &At, name: &str, node: &At) -> bool {
    parent.child(name).is_some_and(|child| child.same(node))
}

pub fn is_call(node: &At) -> bool {
    node.is(k::CALL_EXPRESSION) || node.is(k::NEW_EXPRESSION)
}

pub fn is_inline(node: &At) -> bool {
    node.is(k::ARROW_FUNCTION) || node.is(k::FUNCTION_EXPRESSION)
}

fn called_with_host(node: &At) -> Option<At> {
    let access = node
        .parent()
        .filter(|parent| parent.is(k::PROPERTY_ACCESS_EXPRESSION) && is_child(parent, "expression", node))?;
    let name = access.child("name").and_then(|name| name.identifier())?;
    (name == "apply" || name == "call").then_some(access)
}

/// The call or `new` expression whose callee is the node, also through its `call` or `apply`.
pub fn called_by(reference: &At) -> Option<At> {
    let node = &called_with_host(reference).unwrap_or_else(|| reference.clone());
    node.parent()
        .filter(|parent| is_call(parent) && is_child(parent, "expression", node))
}

pub fn called_name(call: &At) -> String {
    let callee = call.child("expression");
    let name = callee.and_then(|callee| {
        if callee.is(k::PROPERTY_ACCESS_EXPRESSION) {
            callee.child("name")
        } else {
            Some(callee)
        }
    });
    name.and_then(|name| name.identifier()).unwrap_or_default()
}

pub fn starts(call: &At) -> bool {
    begins_with(&called_name(call), &STARTS)
}

pub fn takes_in(call: &At) -> bool {
    starts(call) || begins_with(&called_name(call), &TAKES_IN)
}

/// Whether the object of the call holds on to what it gets, or a function does that gets or adds an entry.
pub fn keeps(call: &At) -> bool {
    let name = called_name(call);
    if call
        .child("expression")
        .is_some_and(|callee| callee.is(k::PROPERTY_ACCESS_EXPRESSION))
    {
        return begins_with(name.strip_prefix('_').unwrap_or(&name), &KEEPS);
    }
    begins_with(&name, &GETS_OR_KEEPS)
}

/// Whether the object of the call holds on to what a function gives that is written in the call.
pub fn keeps_result(call: &At) -> bool {
    let method = call
        .child("expression")
        .is_some_and(|callee| callee.is(k::PROPERTY_ACCESS_EXPRESSION));
    method && begins_with(&called_name(call), &KEEPS_RESULT)
}

/// A `new` whose result nobody takes: its constructor is all that can hand the object on.
pub fn is_dropped_creation(value: &At) -> bool {
    value.is(k::NEW_EXPRESSION)
        && value
            .parent()
            .is_some_and(|parent| parent.is(k::EXPRESSION_STATEMENT) || parent.is(k::VOID_EXPRESSION))
}

pub fn runs_at_once(value: &At, call: &At) -> bool {
    RUNS_AT_ONCE.contains(&called_name(call).as_str()) && !is_child(call, "expression", value)
}

pub fn function_around(node: &At) -> Option<At> {
    node.chain().skip(1).find(|ancestor| is_function_like(ancestor.kind()))
}

pub fn is_returned(value: &At) -> bool {
    value.parent().is_some_and(|parent| {
        parent.is(k::RETURN_STATEMENT) || (parent.is(k::ARROW_FUNCTION) && is_child(&parent, "body", value))
    })
}

fn is_waited_for(value: &At) -> bool {
    let in_async =
        || function_around(value).is_some_and(|function| function.table.has_modifier(function.index, k::ASYNC_KEYWORD));
    value.parent().is_some_and(|parent| parent.is(k::AWAIT_EXPRESSION)) || (is_returned(value) && in_async())
}

pub fn ends_when_done(value: &At) -> bool {
    value.is(k::CALL_EXPRESSION) && !begins_with(&called_name(value), &MAKES) && is_waited_for(value)
}

pub fn is_kept_or_dropped(call: &At) -> bool {
    call.parent()
        .is_some_and(|parent| KEEPS_OR_DROPS.contains(&parent.kind()))
}

/// The object a method is called on, or the one that `Object.assign` fills in.
pub fn receiver_of(call: &At) -> Option<At> {
    let callee = call
        .child("expression")
        .filter(|callee| callee.is(k::PROPERTY_ACCESS_EXPRESSION))?;
    if called_name(call) == "assign" {
        call.listed("arguments").into_iter().next()
    } else {
        callee.child("expression")
    }
}

/// `enteredBy`: the parameter that takes an argument, of a function of the project called by its plain name.
pub fn entered_by(types: &mut Types, argument: &At, call: &At) -> Option<At> {
    call.child("expression").filter(|callee| callee.is(k::IDENTIFIER))?;
    let place = call.listed("arguments").iter().position(|given| given.same(argument))?;
    let declaration = types.resolved_declaration_of(&call.handle())?;
    let function = At::of(types, &declaration).filter(|function| function.child("body").is_some())?;
    let parameter = function.listed("parameters").into_iter().nth(place)?;
    (parameter.is(k::PARAMETER) && parameter.child("dotDotDotToken").is_none()).then_some(parameter)
}

/// `handsOnResult`: whether the result of a function written in a call goes on to the result of that call.
pub fn hands_on_result(function: &At) -> bool {
    let Some(call) = function.parent().filter(is_call) else {
        return false;
    };
    let dropped = call
        .parent()
        .is_some_and(|parent| parent.is(k::EXPRESSION_STATEMENT) || parent.is(k::VOID_EXPRESSION));
    !(dropped || takes_in(&call) || keeps(&call))
}

#[cfg(test)]
mod tests {
    use super::{MAKES, STARTS, begins_with};

    #[test]
    fn a_word_ends_where_the_next_one_starts() {
        assert!(begins_with("start", &STARTS));
        assert!(begins_with("startServer", &STARTS));
        assert!(!begins_with("starting", &STARTS));
        assert!(begins_with("initialize", &MAKES));
        assert!(!begins_with("newest", &MAKES));
    }
}
