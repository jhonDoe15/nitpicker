//! Whether a name or a field still holds the value that a search or a test was about.
use crate::rust::rules::loops::passes::leaving::{Leave, functions, leaves, loop_of};
use crate::rust::rules::support::{View, arguments, callee, declaration, outer_function, receiver};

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
    "remove",
    "replace_range",
    "retain",
    "split_off",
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
        "let_condition" => {
            let lent = view
                .field(node, "pattern")
                .is_some_and(|pattern| view.text(pattern).contains("ref mut "));
            lent && view
                .field(node, "value")
                .is_some_and(|value| is_target(view, value, path))
        }
        "call_expression" => is_changing_call(view, node, path),
        _ => false,
    }
}

/// Whether a call can change the path: a method that does, a method of its owner, or a function that gets it as a
/// `&mut` parameter.
fn is_changing_call(view: &View, call: u32, path: &str) -> bool {
    let given = arguments(view, call);
    let is_lent = |argument: &u32| {
        view.kind(*argument) == "identifier" && is_target(view, *argument, path) && is_mutable(view, *argument)
    };
    if given.iter().any(is_lent) {
        return true;
    }
    let (Some(on), Some(name)) = (receiver(view, call), callee(view, call)) else {
        return false;
    };
    let owns = path
        .strip_prefix(view.text(on))
        .is_some_and(|rest| rest.starts_with('.'));
    let named = matches!(view.kind(on), "identifier" | "field_expression");
    let changing = CHANGES.contains(&name) || (name == "replace" && given.len() == 1);
    (owns && is_mutable(view, on) && !only_reads(view, name)) || (named && changing && is_target(view, on, path))
}

/// Whether the name is a parameter that was handed over as `&mut`.
fn is_mutable(view: &View, name: u32) -> bool {
    if view.text(name) == "self" {
        let parameters = outer_function(view, name).and_then(|function| view.field(function, "parameters"));
        return parameters.is_some_and(|parameters| view.text(parameters).contains("mut self"));
    }
    let holder = declaration(view, name, view.text(name)).filter(|holder| view.kind(*holder) == "parameter");
    let written = holder.and_then(|holder| view.field(holder, "type"));
    written.is_some_and(|written| view.text(written).starts_with('&') && view.text(written).contains("mut "))
}

/// Whether every method of the file with this name takes `&self`.
fn only_reads(view: &View, name: &str) -> bool {
    let methods = functions(view, name);
    let reads = |method: &u32| {
        let first = view
            .field(*method, "parameters")
            .and_then(|list| view.children(list).first().copied());
        first.is_some_and(|first| view.text(first).starts_with('&') && !view.text(first).contains("mut "))
    };
    !methods.is_empty() && methods.iter().all(reads)
}

/// Whether anything in the function around `used` changes what the name holds.
pub fn is_changed(view: &View, used: u32, name: &str) -> bool {
    outer_function(view, used).is_some_and(|function| view.below(function).any(|node| changes(view, node, name)))
}

/// The loop that a block goes on with or ends, or the function that it leaves, on every way through it.
fn way_out(view: &View, block: u32) -> Option<Leave> {
    let last = last_of(view, block)?;
    let is_early = |node: u32| view.kind(node) == "break_expression" && node != last;
    if view.below(block).any(is_early) {
        return None;
    }
    match view.kind(last) {
        "continue_expression" => loop_of(view, last).map(Leave::Loop),
        _ => leaves(view, block),
    }
}

/// Whether the code after a block never runs when the block does: it ends the function, the loop or the pass.
pub fn ends_here(view: &View, block: u32) -> bool {
    way_out(view, block).is_some()
}

/// Whether the code never comes from a change to `to` in one pass: the block around the change leaves, as in
/// `{ at += 1; continue; }`, or the two stand in different branches.
fn is_left_after(view: &View, change: u32, to: u32) -> bool {
    let mut around = change;
    while let Some(outer) = view.parent(around).filter(|outer| !view.below(*outer).contains(&to)) {
        if matches!(view.kind(outer), "closure_expression" | "async_block") {
            return false;
        }
        around = outer;
    }
    let mut at = change;
    while let Some(outer) = view.parent(at).filter(|outer| !view.below(*outer).contains(&to)) {
        let leave = way_out(view, outer).filter(|_| view.kind(outer) == "block");
        if leave.is_some_and(|leave| !matches!(leave, Leave::Loop(pass) if !view.below(pass).contains(&to))) {
            return true;
        }
        at = outer;
    }
    let is_branch = |outer: u32| match view.kind(outer) {
        "match_block" => view
            .field(at, "pattern")
            .is_none_or(|pattern| !view.below(pattern).contains(&change)),
        "if_expression" => view.field(outer, "consequence") == Some(at),
        _ => false,
    };
    view.parent(at).is_some_and(is_branch)
}

/// The last expression of a block, without its semicolon.
fn last_of(view: &View, block: u32) -> Option<u32> {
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
