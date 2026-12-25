use super::{ascii, assigned, bound_value, is_base, is_bytes_of, names};
use crate::rust::rules::support::{View, callee, declaration, receiver};

fn split<'f>(view: &View<'f>, offset: u32) -> Option<(&'f str, usize)> {
    match view.kind(offset) {
        "identifier" => Some((view.text(offset), 0)),
        "binary_expression" if view.marks(offset) == "+" => {
            let (left, right) = (view.field(offset, "left")?, view.field(offset, "right")?);
            let (name, step) = if view.kind(left) == "integer_literal" {
                (right, left)
            } else {
                (left, right)
            };
            let named = view.kind(name) == "identifier";
            named
                .then(|| view.text(step).parse().ok())
                .flatten()
                .map(|step| (view.text(name), step))
        }
        _ => None,
    }
}

/// The pair in `(at, c)` or `Some((at, c))`.
fn pair_of(view: &View, pattern: u32) -> Option<u32> {
    match view.kind(pattern) {
        "tuple_pattern" => Some(pattern),
        "tuple_struct_pattern" => {
            let [constructor, pair] = view.children(pattern)[..] else {
                return None;
            };
            (view.text(constructor) == "Some" && view.kind(pair) == "tuple_pattern").then_some(pair)
        }
        _ => None,
    }
}

/// The character that is bound with the offset `name`, when both come from walking `base`.
pub fn element_of<'f>(view: &View<'f>, at: u32, name: &str, base: &str) -> Option<&'f str> {
    let holder = declaration(view, at, name)?;
    let pattern = pair_of(view, view.field(holder, "pattern")?)?;
    let [offset, element] = names(view, pattern)[..] else {
        return None;
    };
    let mut chain = view.field(holder, "value")?;
    let mut enumerated = false;
    loop {
        if view.kind(chain) == "identifier" {
            chain =
                bound_value(view, chain, view.text(chain)).filter(|value| view.kind(*value) == "call_expression")?;
        }
        if view.kind(chain) != "call_expression" {
            return None;
        }
        let (method, on) = (callee(view, chain)?, receiver(view, chain)?);
        match method {
            "char_indices" => {
                return (view.text(offset) == name && is_base(view, on, base)).then(|| view.text(element));
            }
            "enumerate" => enumerated = true,
            "bytes" if enumerated && is_base(view, on, base) => return Some(view.text(element)),
            "iter" if enumerated && is_bytes_of(view, on, base) => return Some(view.text(element)),
            "skip" | "rev" | "next" | "peekable" if !enumerated => {}
            _ => return None,
        }
        chain = on;
    }
}

fn indexes(view: &View, condition: u32, base: &str, name: &str, step: usize) -> bool {
    view.below(condition)
        .filter(|node| view.kind(*node) == "index_expression")
        .any(|index| {
            let [bytes, offset] = view.children(index)[..] else {
                return false;
            };
            let near = split(view, offset).is_some_and(|(found, at)| found == name && step.checked_sub(at) <= Some(1));
            near && step >= split(view, offset).map_or(0, |(_, at)| at)
                && is_bytes_of(view, bytes, base)
                && ascii::tests(view, condition, view.text(index))
        })
}

/// Whether `value` is `bytes[at]`, the byte of `base` right before `at + 1`.
fn is_byte_before(view: &View, value: u32, base: &str, name: &str, step: usize) -> bool {
    let [bytes, offset] = view.children(value)[..] else {
        return false;
    };
    view.kind(value) == "index_expression"
        && split(view, offset).is_some_and(|(found, at)| found == name && at + 1 == step)
        && is_bytes_of(view, bytes, base)
}

pub fn guarded(view: &View, slice: u32, offset: u32, base: &str) -> bool {
    split(view, offset).is_some_and(|(name, step)| guarded_step(view, slice, offset, (name, step), base))
}

/// Whether the code around `slice` only runs when `name + step` is a boundary, as `offset` reads `name`.
pub fn guarded_step(view: &View, slice: u32, offset: u32, (name, step): (&str, usize), base: &str) -> bool {
    let element = element_of(view, offset, name, base).filter(|_| step <= 1);
    let mut at = slice;
    while let Some(outer) = view.parent(at) {
        let held = match view.kind(outer) {
            "if_expression" if view.field(outer, "consequence") == Some(at) => {
                view.field(outer, "condition").is_some_and(|condition| {
                    element.is_some_and(|element| ascii::tests(view, condition, element))
                        || indexes(view, condition, base, name, step)
                })
            }
            "match_arm" => {
                let matched = view.parent(outer).and_then(|block| view.parent(block));
                let value = matched.and_then(|matched| view.field(matched, "value"));
                let on_element = value.is_some_and(|value| {
                    element.is_some_and(|element| view.text(value).trim_start_matches('*') == element)
                        || is_byte_before(view, value, base, name, step)
                });
                let pattern = view
                    .field(outer, "pattern")
                    .map(|pattern| ascii::unguarded(view, pattern));
                on_element && pattern.is_some_and(ascii::alternatives)
            }
            _ => false,
        };
        if held {
            let before = view.nodes[slice as usize].start;
            return !assigned(view, outer, name, before)
                && element.is_none_or(|element| !assigned(view, outer, element, before));
        }
        at = outer;
    }
    false
}
