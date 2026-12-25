//! Counts that lead from one char boundary of a string to another: the width of the character there, the length of a
//! prefix that the string was tested for, or what was trimmed off its end.
use super::anchors::endings::{LAST, after_last};
use super::anchors::steady::{ends_here, is_changed, is_same};
use super::guard::{element_of, guarded_step};
use super::{assignments, bound_value};
use crate::rust::rules::support::{
    Origin, View, arguments, callee, calls, declaration, origin, outer_function, receiver,
};

pub fn compact(text: &str) -> String {
    text.split_whitespace().collect()
}

fn value_text(view: &View, name: u32) -> Option<String> {
    match origin(view, name, view.text(name)) {
        Origin::Value(value) => Some(compact(view.text(value))),
        _ => None,
    }
}

fn is_width(view: &View, value: u32) -> bool {
    view.below(value)
        .any(|node| matches!(view.kind(node), "identifier" | "field_identifier") && view.text(node) == "len_utf8")
}

/// Whether the character at `left` is read by this text: `text[at..].chars().next()` and what follows it.
fn reads_at(view: &View, left: u32, base: &str, read: &str) -> bool {
    read.starts_with(&format!("{base}[{}..].chars().next()", view.text(left)))
}

/// Whether a value is the width of the character at `left`: read from there, or of the `c` that is bound with it as
/// `(at, c)` while walking `base`.
fn is_width_at(view: &View, value: u32, left: u32, base: &str) -> bool {
    if is_width(view, value) && reads_at(view, left, base, &compact(view.text(value))) {
        return true;
    }
    let Some(letter) = receiver(view, value).filter(|_| callee(view, value) == Some("len_utf8")) else {
        return false;
    };
    let holder = declaration(view, letter, view.text(letter));
    let paired = holder.is_some()
        && holder == declaration(view, left, view.text(left))
        && element_of(view, left, view.text(left), base) == Some(view.text(letter));
    paired || value_text(view, letter).is_some_and(|read| reads_at(view, left, base, &read))
}

/// Whether the variable is assigned in the bytes between two nodes.
fn moved_between(view: &View, name: u32, from: u32, to: u32) -> bool {
    let span = view.nodes[from as usize].end..view.nodes[to as usize].start;
    assignments(view, name, view.text(name))
        .iter()
        .any(|node| span.contains(&view.nodes[*node as usize].start))
}

/// Whether the string was tested for a start of `named` and at least `count` more ASCII characters, on the way to `at`.
fn tested_start(view: &View, at: u32, named: &str, count: usize, base: &str) -> bool {
    let holds = |call: u32| {
        let pattern = arguments(view, call)
            .first()
            .map(|pattern| view.text(*pattern))
            .unwrap_or_default();
        let rest = pattern.split_once(&format!("\"{{{named}}}")).map(|(_, rest)| rest);
        rest.is_some_and(|rest| {
            rest.chars()
                .take_while(|letter| letter.is_ascii() && !matches!(letter, '"' | '{' | '\\'))
                .count()
                >= count
        })
    };
    let starts = |call: &u32| {
        matches!(callee(view, *call), Some("starts_with" | "strip_prefix"))
            && receiver(view, *call).is_some_and(|on| view.text(on) == base)
            && holds(*call)
    };
    outer_function(view, at).is_some_and(|function| {
        calls(view, function)
            .into_iter()
            .filter(starts)
            .any(|call| decides(view, call, at))
    })
}

/// Whether a condition is true only when the test in it is.
fn needs(view: &View, condition: u32, test: u32) -> bool {
    match view.kind(condition) {
        _ if condition == test => true,
        "binary_expression" if view.marks(condition) == "&&" => {
            view.children(condition).iter().any(|side| needs(view, *side, test))
        }
        "let_chain" | "parenthesized_expression" => {
            view.children(condition).iter().any(|side| needs(view, *side, test))
        }
        "let_condition" => {
            let some = view
                .field(condition, "pattern")
                .is_some_and(|pattern| view.text(pattern).starts_with("Some("));
            some && view.field(condition, "value") == Some(test)
        }
        _ => false,
    }
}

/// Whether a condition is true whenever the test in it is false: `!test`, alone or as a side of `||`.
fn fails_with(view: &View, condition: u32, test: u32) -> bool {
    match view.kind(condition) {
        "unary_expression" => {
            view.text(condition).starts_with('!')
                && view
                    .children(condition)
                    .last()
                    .is_some_and(|inner| needs(view, *inner, test))
        }
        "binary_expression" if view.marks(condition) == "||" => view
            .children(condition)
            .iter()
            .any(|side| fails_with(view, *side, test)),
        "parenthesized_expression" => view
            .children(condition)
            .iter()
            .any(|side| fails_with(view, *side, test)),
        _ => false,
    }
}

/// Whether the code at `at` only runs when the test was true.
fn decides(view: &View, test: u32, at: u32) -> bool {
    let mut inner = at;
    while let Some(outer) = view.parent(inner) {
        let condition = view.field(outer, "condition");
        let held = match view.kind(outer) {
            "if_expression" if view.field(outer, "consequence") == Some(inner) => {
                condition.is_some_and(|condition| needs(view, condition, test))
            }
            "if_expression" if view.field(outer, "alternative") == Some(inner) => {
                condition.is_some_and(|condition| fails_with(view, condition, test))
            }
            "binary_expression" if view.marks(outer) == "&&" && view.field(outer, "right") == Some(inner) => {
                view.field(outer, "left").is_some_and(|left| needs(view, left, test))
            }
            "block" => {
                let earlier = view.children(outer).iter().take_while(|part| **part != inner);
                earlier.filter_map(|part| view.children(*part).first()).any(|check| {
                    view.kind(*check) == "if_expression"
                        && view
                            .field(*check, "condition")
                            .is_some_and(|condition| fails_with(view, condition, test))
                        && view
                            .field(*check, "consequence")
                            .is_some_and(|block| ends_here(view, block))
                })
            }
            "function_item" => return false,
            _ => false,
        };
        if held {
            return true;
        }
        inner = outer;
    }
    false
}

/// Whether `left + right` is `name.len() + 1`, and `base` was tested for a start of `name` and one ASCII character.
pub fn starts_with(view: &View, left: u32, right: u32, base: &str) -> bool {
    if view.kind(right) != "integer_literal"
        || view.kind(left) != "call_expression"
        || callee(view, left) != Some("len")
    {
        return false;
    }
    let named = receiver(view, left).map(|named| view.text(named)).unwrap_or_default();
    view.text(right)
        .parse()
        .is_ok_and(|count| tested_start(view, left, named, count, base))
}

/// Whether `left + right` is a boundary of `base` when `left` is one.
pub fn leads_on(view: &View, left: u32, right: u32, base: &str) -> bool {
    match view.kind(right) {
        "identifier" => {
            let value = bound_value(view, right, view.text(right));
            value.is_some_and(|value| is_width_at(view, value, left, base) && !moved_between(view, left, value, right))
        }
        "call_expression" if matches!(callee(view, right), Some("start" | "end")) => {
            let found = receiver(view, right).filter(|found| view.kind(*found) == "identifier");
            let from = format!("{base}[{}..]", view.text(left));
            found
                .and_then(|found| value_text(view, found))
                .is_some_and(|value| value.contains(&from))
        }
        "integer_literal" => starts_with(view, left, right, base),
        _ => false,
    }
}

/// Whether `left += right`, at `node`, leads from one boundary of `base` to another.
pub fn moves_on(view: &View, node: u32, left: u32, right: u32, base: &str) -> bool {
    let step = view.text(right).parse::<usize>().ok();
    leads_on(view, left, right, base)
        || is_width_at(view, right, left, base)
        || step.is_some_and(|step| guarded_step(view, node, left, (view.text(left), step), base))
}

/// The call behind an expression: itself, or the value of a name that nothing changes later.
fn call_behind(view: &View, node: u32) -> Option<u32> {
    match view.kind(node) {
        "identifier" => match origin(view, node, view.text(node)) {
            Origin::Value(value) if !is_changed(view, node, view.text(node)) => Some(value),
            _ => None,
        },
        _ => Some(node),
    }
}

/// Whether `left - right` is where the line of a place in the text starts: the byte offset of a syntax node's start
/// or end, less the column there, which counts bytes too.
pub fn is_line_start(view: &View, left: u32, right: u32) -> bool {
    let column = view.field(right, "field").filter(|field| view.text(*field) == "column");
    let point = column.and_then(|_| call_behind(view, view.field(right, "value")?));
    let Some((byte, point)) = call_behind(view, left).zip(point) else {
        return false;
    };
    let pair = (callee(view, byte), callee(view, point));
    let same_end = matches!(
        pair,
        (Some("start_byte"), Some("start_position")) | (Some("end_byte"), Some("end_position"))
    );
    let nodes = receiver(view, byte).zip(receiver(view, point)).filter(|_| same_end);
    nodes.is_some_and(|(one, other)| {
        let (first, last) = if one < other { (one, other) } else { (other, one) };
        view.text(one) == view.text(other) && is_same(view, view.text(one), first, last)
    })
}

/// Whether `base.len() - count` is a boundary of `base`.
pub fn leads_back(view: &View, end: u32, count: u32, base: &str) -> bool {
    match view.kind(count) {
        "integer_literal" => view.text(count) == "1" && after_last(view, end, base),
        "call_expression" if callee(view, count) == Some("len_utf8") => {
            let last = receiver(view, count).and_then(|last| value_text(view, last));
            last.is_some_and(|value| {
                LAST.iter()
                    .take(2)
                    .any(|read| value.starts_with(&format!("{base}.{read}")))
            })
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
