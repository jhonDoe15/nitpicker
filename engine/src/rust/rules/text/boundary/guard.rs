use super::{ascii, assigned, is_base, is_bytes_of, names};
use crate::rust::rules::support::{View, callee, declaration, receiver};

fn split<'f>(view: &View<'f>, offset: u32) -> Option<(&'f str, usize)> {
    match view.kind(offset) {
        "identifier" => Some((view.text(offset), 0)),
        "binary_expression" if view.marks(offset) == "+" => {
            let (left, right) = (view.field(offset, "left")?, view.field(offset, "right")?);
            let (name, step) = if view.kind(left) == "integer_literal" { (right, left) } else { (left, right) };
            let named = view.kind(name) == "identifier";
            named.then(|| view.text(step).parse().ok()).flatten().map(|step| (view.text(name), step))
        }
        _ => None,
    }
}

fn element_of<'f>(view: &View<'f>, at: u32, name: &str, base: &str) -> Option<&'f str> {
    let holder = declaration(view, at, name)?;
    let pattern = view.field(holder, "pattern").filter(|pattern| view.kind(*pattern) == "tuple_pattern")?;
    let [offset, element] = names(view, pattern)[..] else { return None };
    let mut chain = view.field(holder, "value")?;
    let mut enumerated = false;
    while view.kind(chain) == "call_expression" {
        let (method, on) = (callee(view, chain)?, receiver(view, chain)?);
        match method {
            "char_indices" => return (view.text(offset) == name && is_base(view, on, base)).then(|| view.text(element)),
            "enumerate" => enumerated = true,
            "bytes" if enumerated && is_base(view, on, base) => return Some(view.text(element)),
            "iter" if enumerated && is_bytes_of(view, on, base) => return Some(view.text(element)),
            "skip" | "rev" if !enumerated => {}
            _ => return None,
        }
        chain = on;
    }
    None
}

fn indexes(view: &View, condition: u32, base: &str, name: &str, step: usize) -> bool {
    view.below(condition).filter(|node| view.kind(*node) == "index_expression").any(|index| {
        let [bytes, offset] = view.children(index)[..] else { return false };
        let near = split(view, offset).is_some_and(|(found, at)| found == name && step.checked_sub(at) <= Some(1));
        near && step >= split(view, offset).map_or(0, |(_, at)| at)
            && is_bytes_of(view, bytes, base)
            && ascii::tests(view, condition, view.text(index))
    })
}

pub fn guarded(view: &View, slice: u32, offset: u32, base: &str) -> bool {
    let Some((name, step)) = split(view, offset) else { return false };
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
            "match_arm" => element.is_some_and(|element| {
                let matched = view.parent(outer).and_then(|block| view.parent(block));
                let on_element = matched.and_then(|matched| view.field(matched, "value"));
                on_element.is_some_and(|value| view.text(value).trim_start_matches('*') == element)
                    && view.field(outer, "pattern").is_some_and(|pattern| ascii::alternatives(view.text(pattern)))
            }),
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
