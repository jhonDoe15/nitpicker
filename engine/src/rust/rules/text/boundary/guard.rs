use super::anchors::compared::Offset;
use super::anchors::steady::{ends_here, is_changed, is_same, paths};
use super::{ascii, bound_value, is_base, is_bytes_of, names};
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
    if [offset, element]
        .into_iter()
        .any(|part| is_changed(view, at, view.text(part)))
    {
        return None;
    }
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
                let is_walked = view.text(offset) == name && is_base(view, on, base) && is_same(view, base, on, at);
                return is_walked.then(|| view.text(element));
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

/// Whether a matched value holds the bytes around the offset, at the same place as the pattern does.
fn is_matched(view: &View, value: u32, pattern: u32, offset: &Offset) -> bool {
    let pattern = ascii::unguarded(view, pattern);
    if view.kind(value) != "tuple_expression" {
        return offset.is_read_by(view, value, pattern);
    }
    let parts = pattern.strip_prefix('(').and_then(|rest| rest.strip_suffix(')'));
    let parts = parts.map(|parts| ascii::split(parts, ',')).unwrap_or_default();
    let values = view.children(value);
    values.len() == parts.len()
        && values
            .iter()
            .zip(parts)
            .any(|(value, part)| offset.is_read_by(view, *value, part))
}

/// The condition of the last `if` before `at` that leaves unless the bytes around the offset are ASCII ones.
fn left_before(view: &View, block: u32, at: u32, offset: &Offset) -> Option<u32> {
    let parts = view.children(block);
    let here = parts.iter().position(|part| *part == at)?;
    let earlier = parts[..here].iter().rev();
    let mut checks = earlier.filter_map(|part| view.children(*part).first().copied());
    checks.find_map(|check| {
        let is_check = view.kind(check) == "if_expression" && ends_here(view, view.field(check, "consequence")?);
        let condition = view.field(check, "condition").filter(|_| is_check)?;
        offset.is_settled(view, condition, false).then_some(condition)
    })
}

/// Whether all that a guard was about holds the same value where the offset is read: the offset, the string, and the
/// character that was bound with the offset.
fn is_current(view: &View, guard: u32, offset: &Offset) -> bool {
    let bindings = view.below(guard).filter(|node| view.kind(*node) == "let_condition");
    let bindings: Vec<u32> = bindings.filter_map(|binding| view.field(binding, "pattern")).collect();
    let read = |path: &str| {
        let root = path.split('.').next();
        let is_read = |node: &u32| !bindings.iter().any(|pattern| view.below(*pattern).contains(node));
        let mut names = view.below(guard).filter(|node| Some(view.text(*node)) == root);
        names.find(is_read).unwrap_or(guard)
    };
    let kept = |text: &str| paths(text).all(|path| is_same(view, path, read(path), offset.node));
    let is_own = offset.element.zip(offset.named).is_none_or(|(element, (name, _))| {
        declaration(view, read(element), element) == declaration(view, offset.node, name)
    });
    kept(view.text(offset.node)) && kept(offset.base) && is_own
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
    let holds = |condition: &u32| {
        let read = named.is_some_and(|(name, step)| indexes(view, *condition, base, name, step));
        read || element.is_some_and(|element| ascii::tests(view, *condition, element))
            || offset.is_settled(view, *condition, true)
    };
    let mut at = slice;
    while let Some(outer) = view.parent(at).filter(|outer| view.kind(*outer) != "function_item") {
        let is_part = |name: &str| view.field(outer, name) == Some(at);
        let condition = view.field(outer, "condition");
        let guard = match view.kind(outer) {
            "if_expression" if is_part("consequence") => condition.filter(holds),
            "binary_expression" if is_part("right") && view.marks(outer) == "&&" => {
                view.field(outer, "left").filter(holds)
            }
            "if_expression" if is_part("alternative") => {
                condition.filter(|condition| offset.is_settled(view, *condition, false))
            }
            "while_expression" if is_part("body") => condition.filter(holds),
            "match_arm" => {
                let matched = view.parent(outer).and_then(|block| view.parent(block));
                let value = matched.and_then(|matched| view.field(matched, "value"));
                let pattern = view.field(outer, "pattern");
                let held = value
                    .zip(pattern)
                    .filter(|(value, pattern)| is_matched(view, *value, *pattern, &offset));
                held.map(|(value, _)| value)
            }
            "block" => left_before(view, outer, at, &offset),
            _ => None,
        };
        if guard.is_some_and(|guard| is_current(view, guard, &offset)) {
            return true;
        }
        at = outer;
    }
    false
}
