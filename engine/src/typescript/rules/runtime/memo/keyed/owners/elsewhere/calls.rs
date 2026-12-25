//! Ported from `elsewhere/calls.mts`: what a call does with the values it gets, by its name and its place.
use crate::typescript::rules::effects::flow::is_function_like;
use crate::typescript::rules::effects::views::At;
use crate::typescript::types::tables::kind as k;

const STARTS: [&str; 10] = ["boot", "bootstrap", "connect", "launch", "listen", "login", "schedule", "serve", "start", "watch"];
const TAKES_IN: [&str; 9] = ["addEventListener", "addListener", "mount", "on", "once", "register", "setInterval", "subscribe", "use"];
const MAKES: [&str; 8] = ["build", "create", "init", "initialize", "make", "new", "open", "setup"];
const RUNS_AT_ONCE: [&str; 12] =
    ["every", "filter", "find", "findIndex", "flatMap", "forEach", "from", "map", "reduce", "some", "sort", "toSorted"];
const KEEPS_OR_DROPS: [u32; 5] =
    [k::VARIABLE_DECLARATION, k::PROPERTY_DECLARATION, k::BINARY_EXPRESSION, k::VOID_EXPRESSION, k::EXPRESSION_STATEMENT];

/// Whether the name is one of the words, or starts with one that a new word follows.
fn begins_with(name: &str, words: &[&str]) -> bool {
    words.iter().any(|word| name.strip_prefix(word).is_some_and(|rest| !rest.starts_with(|next: char| next.is_ascii_lowercase())))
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

/// The call or `new` expression whose callee is the node.
pub fn called_by(node: &At) -> Option<At> {
    node.parent().filter(|parent| is_call(parent) && is_child(parent, "expression", node))
}

fn called_name(call: &At) -> String {
    let callee = call.child("expression");
    let name = callee.and_then(|callee| if callee.is(k::PROPERTY_ACCESS_EXPRESSION) { callee.child("name") } else { Some(callee) });
    name.and_then(|name| name.identifier()).unwrap_or_default()
}

pub fn starts(call: &At) -> bool {
    begins_with(&called_name(call), &STARTS)
}

pub fn takes_in(call: &At) -> bool {
    starts(call) || begins_with(&called_name(call), &TAKES_IN)
}

pub fn runs_at_once(value: &At, call: &At) -> bool {
    RUNS_AT_ONCE.contains(&called_name(call).as_str()) && !is_child(call, "expression", value)
}

pub fn function_around(node: &At) -> Option<At> {
    node.chain().skip(1).find(|ancestor| is_function_like(ancestor.kind()))
}

pub fn is_returned(value: &At) -> bool {
    value
        .parent()
        .is_some_and(|parent| parent.is(k::RETURN_STATEMENT) || (parent.is(k::ARROW_FUNCTION) && is_child(&parent, "body", value)))
}

fn is_waited_for(value: &At) -> bool {
    let in_async = || function_around(value).is_some_and(|function| function.table.has_modifier(function.index, k::ASYNC_KEYWORD));
    value.parent().is_some_and(|parent| parent.is(k::AWAIT_EXPRESSION)) || (is_returned(value) && in_async())
}

pub fn ends_when_done(value: &At) -> bool {
    value.is(k::CALL_EXPRESSION) && !begins_with(&called_name(value), &MAKES) && is_waited_for(value)
}

pub fn is_kept_or_dropped(call: &At) -> bool {
    call.parent().is_some_and(|parent| KEEPS_OR_DROPS.contains(&parent.kind()))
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
