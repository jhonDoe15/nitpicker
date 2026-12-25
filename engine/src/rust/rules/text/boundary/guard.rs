use super::anchors::compared::Offset;
use super::{ascii, bound_value, is_base, is_bytes_of, names};
use crate::rust::rules::loops::passes::leaving::leaves;
use crate::rust::rules::support::{View, callee, declaration, receiver};

pub fn split<'f>(view: &View<'f>, offset: u32) -> Option<(&'f str, usize)> {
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
            "skip" | "skip_while" | "take_while" | "filter" | "rev" | "next" | "peekable" if !enumerated => {}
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

/// Whether a matched value holds the character that the offset stands behind, at the same place as the pattern does.
fn is_matched(view: &View, value: u32, pattern: u32, offset: &Offset) -> bool {
    let Some((name, step)) = offset.named else { return false };
    let is_read = |value: u32| {
        offset.element == Some(view.text(value).trim_start_matches('*'))
            || is_byte_before(view, value, offset.base, name, step)
    };
    if view.kind(value) != "tuple_expression" {
        return is_read(value) && ascii::alternatives(ascii::unguarded(view, pattern));
    }
    let whole = view
        .children(pattern)
        .first()
        .copied()
        .filter(|whole| view.kind(*whole) == "tuple_pattern");
    let values = view.children(value).iter();
    whole.is_some_and(|whole| {
        let mut both = values.zip(view.children(whole));
        both.any(|(value, part)| is_read(*value) && ascii::alternatives(view.text(*part)))
    })
}

/// Whether the variable is given another value between the node `from` and the slice, or later in a loop around the
/// slice that began after `from`.
fn moved_since(view: &View, scope: u32, from: u32, name: &str, slice: u32) -> bool {
    let (from, slice) = (view.nodes[from as usize].start, &view.nodes[slice as usize]);
    let repeats = |node: u32| {
        let mut at = node;
        while let Some(outer) = view.parent(at).filter(|outer| *outer != scope) {
            let around = &view.nodes[outer as usize];
            let is_loop = matches!(
                view.kind(outer),
                "loop_expression" | "while_expression" | "for_expression"
            );
            if is_loop && around.start >= from && around.start <= slice.start && around.end >= slice.end {
                return true;
            }
            at = outer;
        }
        false
    };
    view.below(scope).any(|node| {
        let writes = matches!(view.kind(node), "assignment_expression" | "compound_assignment_expr");
        let target = writes.then(|| view.field(node, "left")).flatten();
        let (start, end) = (view.nodes[node as usize].start, view.nodes[node as usize].end);
        let between = start >= from && end <= slice.start;
        target.is_some_and(|left| view.text(left) == name) && (between || (start >= from && repeats(node)))
    })
}

/// Whether the name that is read at `node` was bound after the guard, so that the guard was about another value.
fn is_bound_after(view: &View, guard: u32, name: &str, node: u32) -> bool {
    declaration(view, node, name)
        .is_some_and(|holder| view.nodes[holder as usize].start >= view.nodes[guard as usize].end)
}

/// Whether the code after a block never runs when the block does: it ends the function, the loop or the pass.
pub fn ends_here(view: &View, block: u32) -> bool {
    let last = view.children(block).last().copied();
    let last = last.map(|last| match view.kind(last) {
        "expression_statement" => view.children(last).first().copied().unwrap_or(last),
        _ => last,
    });
    last.is_some_and(|last| view.kind(last) == "continue_expression") || leaves(view, block).is_some()
}

/// The earlier `if` of a block that leaves unless the bytes around the offset are ASCII ones.
fn left_before(view: &View, block: u32, at: u32, offset: &Offset) -> Option<u32> {
    let earlier = view.children(block).iter().take_while(|part| **part != at);
    earlier
        .filter_map(|part| view.children(*part).first().copied())
        .find(|check| {
            let field = |name: &str| view.field(*check, name);
            view.kind(*check) == "if_expression"
                && field("condition").is_some_and(|condition| offset.is_settled(view, condition, false))
                && field("consequence").is_some_and(|block| ends_here(view, block))
        })
}

pub fn guarded(view: &View, slice: u32, offset: u32, base: &str) -> bool {
    settled(view, slice, offset, split(view, offset), base)
}

/// Whether the code around `slice` only runs when `name + step` is a boundary, as `offset` reads `name`.
pub fn guarded_step(view: &View, slice: u32, offset: u32, named: (&str, usize), base: &str) -> bool {
    settled(view, slice, offset, Some(named), base)
}

fn settled(view: &View, slice: u32, node: u32, named: Option<(&str, usize)>, base: &str) -> bool {
    let element = named.and_then(|(name, step)| element_of(view, node, name, base).filter(|_| step <= 1));
    let offset = Offset {
        node,
        base,
        named,
        element,
    };
    let holds = |condition: u32| {
        let read = named.is_some_and(|(name, step)| indexes(view, condition, base, name, step));
        read || element.is_some_and(|element| ascii::tests(view, condition, element))
            || offset.is_settled(view, condition, true)
    };
    let mut at = slice;
    while let Some(outer) = view.parent(at) {
        let guard = match view.kind(outer) {
            "if_expression" if view.field(outer, "consequence") == Some(at) => {
                view.field(outer, "condition").filter(|condition| holds(*condition))
            }
            "while_expression" if view.field(outer, "body") == Some(at) => {
                view.field(outer, "condition").filter(|condition| holds(*condition))
            }
            "match_arm" => {
                let matched = view.parent(outer).and_then(|block| view.parent(block));
                let value = matched.and_then(|matched| view.field(matched, "value"));
                let pattern = view.field(outer, "pattern");
                let held = value
                    .zip(pattern)
                    .filter(|(value, pattern)| is_matched(view, *value, *pattern, &offset));
                held.map(|(_, pattern)| pattern)
            }
            "block" => left_before(view, outer, at, &offset),
            _ => None,
        };
        if let Some(guard) = guard {
            let read = view.below(node).filter(|part| view.kind(*part) == "identifier");
            let names = read.map(|part| view.text(part)).chain(element);
            return !names
                .chain([base])
                .any(|name| moved_since(view, outer, guard, name, slice) || is_bound_after(view, guard, name, node));
        }
        at = outer;
    }
    false
}
