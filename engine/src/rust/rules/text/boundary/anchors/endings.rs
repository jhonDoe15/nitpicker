//! Tests of the last character of a string: `text.chars().last() == Some('/')`, `text.ends_with('/')`, or a helper of
//! the file that is only such a test.
use super::super::lengths::compact;
use super::ascii;
use super::steady::is_same;
use crate::rust::rules::support::{View, arguments, callee, declaration, receiver};

pub const LAST: &[&str] = &[
    "chars().last()",
    "chars().next_back()",
    "bytes().last()",
    "bytes().next_back()",
    "as_bytes().last()",
];

fn reads_last(value: &str, base: &str) -> bool {
    let value = compact(value);
    let value = value
        .trim_start_matches(['&', '*'])
        .trim_end_matches('?')
        .trim_end_matches(".unwrap()");
    let read = value.strip_prefix(base).and_then(|rest| rest.strip_prefix('.'));
    read.is_some_and(|read| LAST.contains(&read.trim_end_matches(".copied()")))
}

fn is_ascii(pattern: &str) -> bool {
    let inner = pattern
        .trim()
        .strip_prefix("Some(")
        .and_then(|rest| rest.strip_suffix(')'));
    ascii::alternatives(inner.unwrap_or(pattern).trim().trim_start_matches('&'))
}

/// Whether a condition is true only when the last character of `base` is an ASCII one that it names.
fn tests_last(view: &View, condition: u32, base: &str) -> bool {
    let pair = |left: &str, right: &str| view.field(condition, left).zip(view.field(condition, right));
    let is_last = |(read, pattern): (u32, u32)| reads_last(view.text(read), base) && is_ascii(view.text(pattern));
    let both = |held: fn(bool, bool) -> bool| {
        pair("left", "right")
            .is_some_and(|(left, right)| held(tests_last(view, left, base), tests_last(view, right, base)))
    };
    match (view.kind(condition), view.marks(condition)) {
        ("binary_expression", "&&") => both(|left, right| left || right),
        ("binary_expression", "||") => both(|left, right| left && right),
        ("binary_expression", "==") => pair("left", "right").is_some_and(is_last),
        ("let_condition", _) => pair("value", "pattern").is_some_and(is_last),
        ("let_chain" | "parenthesized_expression", _) => view
            .children(condition)
            .iter()
            .any(|part| tests_last(view, *part, base)),
        ("call_expression", _) => ends_with_ascii(view, condition, base) || asks_helper(view, condition, base),
        _ => false,
    }
}

fn ends_with_ascii(view: &View, call: u32, base: &str) -> bool {
    let of_base = receiver(view, call).is_some_and(|on| view.text(on) == base);
    let ending = arguments(view, call).first().copied();
    callee(view, call) == Some("ends_with")
        && of_base
        && ending.is_some_and(|end| ascii::width(view.text(end)).is_some())
}

/// Whether `helper(base)` calls a function of the file that is only such a test of its one parameter.
fn asks_helper(view: &View, call: u32, base: &str) -> bool {
    let asked = view
        .field(call, "function")
        .filter(|name| view.kind(*name) == "identifier");
    let [given] = arguments(view, call)[..] else {
        return false;
    };
    let Some(asked) = asked.filter(|_| view.text(given).trim_start_matches('&') == base) else {
        return false;
    };
    if declaration(view, call, view.text(asked)).is_some() {
        return false;
    }
    let of_type = |function: u32| {
        let holder = view.parent(function).and_then(|list| view.parent(list));
        holder.is_some_and(|holder| matches!(view.kind(holder), "impl_item" | "trait_item"))
    };
    let named = |function: &u32| {
        view.kind(*function) == "function_item"
            && !of_type(*function)
            && view
                .field(*function, "name")
                .is_some_and(|name| view.text(name) == view.text(asked))
    };
    let functions: Vec<u32> = view.all().filter(named).collect();
    let [function] = functions[..] else {
        return false;
    };
    let parameters = view.field(function, "parameters").map(|list| view.children(list));
    let body = view.field(function, "body").map(|body| view.children(body));
    let (Some([parameter]), Some([test])) = (parameters, body) else {
        return false;
    };
    let name = view.field(*parameter, "pattern").map(|name| view.text(name));
    name.is_some_and(|name| only_ends_with(view, *test, name))
}

/// Whether a test is `text.ends_with('/')`, or several of them of which one has to hold.
fn only_ends_with(view: &View, test: u32, name: &str) -> bool {
    match view.marks(test) {
        "||" => view.children(test).iter().all(|side| only_ends_with(view, *side, name)),
        _ => view.kind(test) == "call_expression" && ends_with_ascii(view, test, name),
    }
}

/// Whether the code around the slice only runs when the last character of `base` is an ASCII one that it names.
pub fn after_last(view: &View, slice: u32, base: &str) -> bool {
    let mut at = slice;
    while let Some(outer) = view.parent(at).filter(|outer| view.kind(*outer) != "function_item") {
        let held = match view.kind(outer) {
            "if_expression" if view.field(outer, "consequence") == Some(at) => view
                .field(outer, "condition")
                .filter(|condition| tests_last(view, *condition, base)),
            "match_arm" => {
                let matched = view.parent(outer).and_then(|block| view.parent(block));
                let value = matched.and_then(|matched| view.field(matched, "value"));
                let pattern = view.field(outer, "pattern");
                let is_ending = pattern.is_some_and(|pattern| is_ascii(ascii::unguarded(view, pattern)));
                value.filter(|value| is_ending && reads_last(view.text(*value), base))
            }
            _ => None,
        };
        if let Some(test) = held {
            let grows = |node: u32| {
                view.kind(node) == "call_expression"
                    && matches!(callee(view, node), Some("push" | "push_str" | "extend"))
                    && receiver(view, node).is_some_and(|on| view.text(on) == base)
            };
            return is_same(view, base, test, slice) && !view.below(at).any(grows);
        }
        at = outer;
    }
    false
}
