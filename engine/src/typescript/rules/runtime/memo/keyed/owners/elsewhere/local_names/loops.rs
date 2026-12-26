//! Ported from `elsewhere/loops.mts`: whether a loop runs until the program or a stop signal ends it.
use super::super::calls::{called_name, function_around, takes_in};
use crate::typescript::rules::effects::views::At;
use crate::typescript::rules::program_index::nodes::{descendants, text_of};
use crate::typescript::types::tables::kind as k;
use regex::Regex;
use std::sync::LazyLock;

static STOPS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new("(?i)abort|cancel|clos(?:e|ing)|destroy|dispos|running|shut|stop").expect("pattern"));
static NEVER_DONE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new("(?i)consum|event|follow|messag|poll|tail|tick").expect("pattern"));
const FLAGS: [u32; 4] = [
    k::IDENTIFIER,
    k::PROPERTY_ACCESS_EXPRESSION,
    k::PREFIX_UNARY_EXPRESSION,
    k::THIS_KEYWORD,
];
const LOOPS: [u32; 5] = [
    k::DO_STATEMENT,
    k::FOR_IN_STATEMENT,
    k::FOR_OF_STATEMENT,
    k::FOR_STATEMENT,
    k::WHILE_STATEMENT,
];

fn is_stop_flag(test: &At) -> bool {
    STOPS.is_match(text_of(test)) && descendants(test).iter().all(|part| FLAGS.contains(&part.kind()))
}

fn is_breakable(node: &At) -> bool {
    LOOPS.contains(&node.kind()) || node.is(k::SWITCH_STATEMENT)
}

fn is_on_stop(node: &At, around: &At) -> bool {
    node.chain()
        .find(|each| each.same(around) || each.is(k::IF_STATEMENT))
        .filter(|choice| choice.is(k::IF_STATEMENT))
        .and_then(|choice| choice.child("expression"))
        .is_some_and(|test| is_stop_flag(&test))
}

fn is_exit(node: &At, around: &At) -> bool {
    match node.kind() {
        k::RETURN_STATEMENT => true,
        k::BREAK_STATEMENT => {
            node.child("label").is_some()
                || node
                    .chain()
                    .find(is_breakable)
                    .is_some_and(|broken| broken.same(around))
        }
        _ => false,
    }
}

fn same_function(node: &At, other: &At) -> bool {
    match (function_around(node), function_around(other)) {
        (Some(one), Some(two)) => one.same(&two),
        (one, two) => one.is_none() && two.is_none(),
    }
}

fn leaves_loop(node: &At, around: &At) -> bool {
    is_exit(node, around) && same_function(node, around) && !is_on_stop(node, around)
}

/// `endsByItself`: a list that a plainly named function gives, such as the pages of a result.
fn ends_by_itself(source: &At) -> bool {
    source.is(k::CALL_EXPRESSION)
        && source
            .child("expression")
            .is_some_and(|callee| callee.is(k::IDENTIFIER))
        && !takes_in(source)
        && !NEVER_DONE.is_match(&called_name(source))
}

fn is_endless(node: &At) -> bool {
    let expression = node.child("expression");
    match node.kind() {
        k::WHILE_STATEMENT | k::DO_STATEMENT => {
            expression.is_some_and(|condition| condition.is(k::TRUE_KEYWORD) || is_stop_flag(&condition))
        }
        k::FOR_STATEMENT => node.child("condition").is_none(),
        k::FOR_OF_STATEMENT => {
            node.child("awaitModifier").is_some() && !expression.is_some_and(|source| ends_by_itself(&source))
        }
        _ => false,
    }
}

pub fn is_endless_loop(node: &At) -> bool {
    is_endless(node) && !descendants(node).iter().any(|each| leaves_loop(each, node))
}
