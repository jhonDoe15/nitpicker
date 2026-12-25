//! Counts that lead from one char boundary of a string to another: the width of the character there, the length of a
//! prefix that the string was tested for, or what was trimmed off its end.
use super::{ascii, assigned, bound_value};
use crate::rust::rules::support::{Origin, View, arguments, callee, calls, declaration, origin, outer_function, receiver};

const LAST: &[&str] = &["chars().last()", "chars().next_back()", "bytes().last()", "bytes().next_back()", "as_bytes().last()"];

fn compact(text: &str) -> String {
    text.split_whitespace().collect()
}

fn value_text(view: &View, name: u32) -> Option<String> {
    match origin(view, name, view.text(name)) {
        Origin::Value(value) => Some(compact(view.text(value))),
        _ => None,
    }
}

fn is_width(view: &View, value: u32) -> bool {
    view.below(value).any(|node| matches!(view.kind(node), "identifier" | "field_identifier") && view.text(node) == "len_utf8")
}

/// Whether a value is `c.len_utf8()` of the character `c` at the offset: read from there, or bound with it as `(at, c)`.
fn is_width_at(view: &View, value: u32, left: u32, from: &str) -> bool {
    let Some(letter) = receiver(view, value).filter(|_| callee(view, value) == Some("len_utf8")) else { return false };
    let holder = declaration(view, letter, view.text(letter));
    let paired = holder.is_some() && holder == declaration(view, left, view.text(left));
    paired || value_text(view, letter).is_some_and(|read| read.starts_with(from))
}

/// Whether the string was tested for a start of `named` and at least `count` more ASCII characters.
fn tested_start(view: &View, at: u32, named: &str, count: usize, base: &str) -> bool {
    let starts = |call: &u32| {
        matches!(callee(view, *call), Some("starts_with" | "strip_prefix"))
            && receiver(view, *call).is_some_and(|on| view.text(on) == base)
    };
    let holds = |call: u32| {
        let pattern = arguments(view, call).first().map(|pattern| view.text(*pattern)).unwrap_or_default();
        pattern.split_once(&format!("{{{named}}}")).is_some_and(|(_, rest)| {
            rest.chars().take_while(|letter| letter.is_ascii() && !matches!(letter, '"' | '{' | '\\')).count() >= count
        })
    };
    outer_function(view, at).is_some_and(|function| calls(view, function).into_iter().filter(starts).any(holds))
}

/// Whether `left + right` is a boundary of `base` when `left` is one.
pub fn leads_on(view: &View, left: u32, right: u32, base: &str) -> bool {
    let from = format!("{base}[{}..]", view.text(left));
    match view.kind(right) {
        "identifier" => {
            let value = bound_value(view, right, view.text(right)).filter(|value| is_width(view, *value));
            value.is_some_and(|value| compact(view.text(value)).starts_with(&from) || is_width_at(view, value, left, &from))
        }
        "call_expression" if matches!(callee(view, right), Some("start" | "end")) => {
            let found = receiver(view, right).filter(|found| view.kind(*found) == "identifier");
            found.and_then(|found| value_text(view, found)).is_some_and(|value| value.contains(&from))
        }
        "integer_literal" if view.kind(left) == "call_expression" && callee(view, left) == Some("len") => {
            let named = receiver(view, left).map(|named| view.text(named)).unwrap_or_default();
            view.text(right).parse().is_ok_and(|count| tested_start(view, left, named, count, base))
        }
        _ => false,
    }
}

fn reads_last(value: &str, base: &str) -> bool {
    let value = compact(value);
    let value = value.trim_start_matches(['&', '*']).trim_end_matches('?').trim_end_matches(".unwrap()");
    let read = value.strip_prefix(base).and_then(|rest| rest.strip_prefix('.'));
    read.is_some_and(|read| LAST.contains(&read.trim_end_matches(".copied()")))
}

fn is_ascii(pattern: &str) -> bool {
    let inner = pattern.trim().strip_prefix("Some(").and_then(|rest| rest.strip_suffix(')'));
    ascii::alternatives(inner.unwrap_or(pattern).trim().trim_start_matches('&'))
}

fn tests_last(view: &View, condition: u32, base: &str) -> bool {
    let pair = |left: &str, right: &str| view.field(condition, left).zip(view.field(condition, right));
    let is_last = |(read, pattern): (u32, u32)| reads_last(view.text(read), base) && is_ascii(view.text(pattern));
    match (view.kind(condition), view.marks(condition)) {
        ("binary_expression", "&&") => {
            pair("left", "right").is_some_and(|(left, right)| tests_last(view, left, base) || tests_last(view, right, base))
        }
        ("binary_expression", "==") => pair("left", "right").is_some_and(is_last),
        ("let_condition", _) => pair("value", "pattern").is_some_and(is_last),
        ("let_chain", _) => view.children(condition).iter().any(|part| tests_last(view, *part, base)),
        _ => false,
    }
}

/// Whether the code around `at` only runs when the last character of `base` is an ASCII one that it names.
fn after_last(view: &View, slice: u32, base: &str) -> bool {
    let mut at = slice;
    while let Some(outer) = view.parent(at) {
        let held = match view.kind(outer) {
            "if_expression" if view.field(outer, "consequence") == Some(at) => {
                view.field(outer, "condition").is_some_and(|condition| tests_last(view, condition, base))
            }
            "match_arm" => {
                let matched = view.parent(outer).and_then(|block| view.parent(block));
                matched.and_then(|matched| view.field(matched, "value")).is_some_and(|value| reads_last(view.text(value), base))
                    && view.field(outer, "pattern").is_some_and(|pattern| is_ascii(ascii::unguarded(view, pattern)))
            }
            "function_item" => return false,
            _ => false,
        };
        if held {
            return !assigned(view, outer, base, view.nodes[slice as usize].start);
        }
        at = outer;
    }
    false
}

/// Whether `base.len() - count` is a boundary of `base`.
pub fn leads_back(view: &View, end: u32, count: u32, base: &str) -> bool {
    match view.kind(count) {
        "integer_literal" => view.text(count) == "1" && after_last(view, end, base),
        "call_expression" if callee(view, count) == Some("len_utf8") => {
            let last = receiver(view, count).and_then(|last| value_text(view, last));
            last.is_some_and(|value| LAST.iter().take(2).any(|read| value.starts_with(&format!("{base}.{read}"))))
        }
        "identifier" => {
            let trimmed = bound_value(view, count, view.text(count)).map(|value| compact(view.text(value)));
            trimmed.is_some_and(|value| {
                let rest = value.strip_prefix(&format!("{base}.len()-{base}.trim_end"));
                rest.is_some_and(|rest| rest.ends_with(").len()"))
            })
        }
        _ => false,
    }
}
