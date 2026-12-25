//! Whether a name or a field still holds the value that a search or a test was about.
use crate::rust::rules::loops::passes::leaving::{Leave, leaves, loop_of};
use crate::rust::rules::support::{View, callee, declaration, outer_function, receiver};

/// Methods that change the text, the list or the option they are called on.
const CHANGES: &[&str] = &[
    "as_deref_mut",
    "as_mut",
    "as_mut_str",
    "clear",
    "drain",
    "get_or_insert",
    "get_or_insert_with",
    "insert",
    "insert_str",
    "iter_mut",
    "pop",
    "push",
    "push_str",
    "remove",
    "replace_range",
    "retain",
    "take",
    "truncate",
];
const REPEATS: &[&str] = &[
    "loop_expression",
    "while_expression",
    "for_expression",
    "closure_expression",
];

/// The names and fields that an expression reads: `self.text` and `from` of `self.text[from..]`.
pub fn paths(text: &str) -> impl Iterator<Item = &str> {
    text.split("..")
        .flat_map(|part| part.split(|letter: char| !(letter.is_alphanumeric() || matches!(letter, '_' | '.'))))
        .map(|part| part.trim_matches('.'))
        .filter(|part| part.starts_with(|first: char| first.is_alphabetic() || first == '_'))
}

/// Whether a change of one path changes the other: they are the same, or one is a field of the other.
fn overlap(one: &str, other: &str) -> bool {
    let holds = |outer: &str, inner: &str| inner.strip_prefix(outer).is_some_and(|rest| rest.starts_with('.'));
    one == other || holds(one, other) || holds(other, one)
}

fn is_target(view: &View, target: u32, path: &str) -> bool {
    match view.kind(target) {
        "tuple_expression" => view.children(target).iter().any(|part| is_target(view, *part, path)),
        _ => paths(view.text(target))
            .next()
            .is_some_and(|changed| overlap(changed, path)),
    }
}

fn changes(view: &View, node: u32, path: &str) -> bool {
    match view.kind(node) {
        "assignment_expression" | "compound_assignment_expr" => {
            view.field(node, "left").is_some_and(|left| is_target(view, left, path))
        }
        "reference_expression" => {
            let lent = view.text(node).starts_with("&mut ").then(|| view.field(node, "value"));
            lent.flatten().is_some_and(|value| is_target(view, value, path))
        }
        "call_expression" => {
            let Some(on) = receiver(view, node) else { return false };
            let own = view.text(on) == "self" && path.starts_with("self.") && takes_mutable_self(view, node);
            let named = matches!(view.kind(on), "identifier" | "field_expression");
            own || named && callee(view, node).is_some_and(|name| CHANGES.contains(&name)) && is_target(view, on, path)
        }
        _ => false,
    }
}

fn takes_mutable_self(view: &View, node: u32) -> bool {
    let parameters = outer_function(view, node).and_then(|function| view.field(function, "parameters"));
    parameters.is_some_and(|parameters| view.text(parameters).contains("mut self"))
}

/// Whether anything in the function around `used` changes what the name holds.
pub fn is_changed(view: &View, used: u32, name: &str) -> bool {
    outer_function(view, used).is_some_and(|function| view.below(function).any(|node| changes(view, node, name)))
}

/// Whether the code never comes from a change to `to` in one pass: the block around the change leaves, as in
/// `{ at += 1; continue; }`, or the two stand in different branches.
fn is_left_after(view: &View, change: u32, to: u32) -> bool {
    let mut at = change;
    while let Some(outer) = view.parent(at).filter(|outer| !view.below(*outer).contains(&to)) {
        let ended = match last_of(view, outer) {
            Some(last) if view.kind(last) == "continue_expression" => loop_of(view, last),
            _ => match leaves(view, outer).filter(|_| view.kind(outer) == "block") {
                Some(Leave::Function) => return true,
                Some(Leave::Loop(pass)) => Some(pass),
                None => None,
            },
        };
        if ended.is_some_and(|pass| view.below(pass).contains(&to)) {
            return true;
        }
        at = outer;
    }
    let is_branch = |outer: u32| match view.kind(outer) {
        "match_block" => true,
        "if_expression" => view.field(outer, "consequence") == Some(at),
        _ => false,
    };
    view.parent(at).is_some_and(is_branch)
}

/// The last expression of a block, without its semicolon.
pub fn last_of(view: &View, block: u32) -> Option<u32> {
    let last = view
        .children(block)
        .last()
        .copied()
        .filter(|_| view.kind(block) == "block")?;
    match view.kind(last) {
        "expression_statement" => view.children(last).first().copied(),
        _ => Some(last),
    }
}

fn is_kept(view: &View, path: &str, from: u32, to: u32) -> bool {
    let root = path.split('.').next().unwrap_or(path);
    if declaration(view, from, root) != declaration(view, to, root) {
        return false;
    }
    let Some(function) = outer_function(view, to) else {
        return true;
    };
    let (read, used) = (view.nodes[from as usize].start, view.nodes[to as usize].start);
    let mut again = None;
    let mut at = to;
    while let Some(outer) = view.parent(at).filter(|outer| *outer != function) {
        if REPEATS.contains(&view.kind(outer)) && !view.below(outer).contains(&from) {
            again = Some(outer);
        }
        at = outer;
    }
    let repeats = again.is_some_and(|pass| view.below(pass).any(|node| changes(view, node, path)));
    let between = |node: &u32| (read + 1..=used).contains(&view.nodes[*node as usize].end);
    let between = view.below(function).filter(between);
    let mut changed = between.filter(|node| changes(view, *node, path));
    !repeats && changed.all(|node| is_left_after(view, node, to))
}

/// Whether every name in `text` holds the same value at `to` as at `from`, on each pass of the loops between them.
pub fn is_same(view: &View, text: &str, from: u32, to: u32) -> bool {
    paths(text).all(|path| is_kept(view, path, from, to))
}
