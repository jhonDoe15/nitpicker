//! `no-replacing-collection-merge` (#2209): a map whose values are collections, merged by `extend` or by an
//! unguarded `insert` of the values of another map, so a key both hold loses the values it had.
use super::fresh::fresh_keys;
use crate::engine::finding::Finding;
use crate::engine::source::SourceFile;
use crate::rust::rules::support::{
    Origin, View, arguments, bound, bound_within, callee, calls, in_test, origin, outer_function, reads, receiver,
    report,
};
use std::collections::HashSet;

pub const ID: &str = "no-replacing-collection-merge";
const MAPS: &[&str] = &["HashMap", "BTreeMap", "IndexMap", "FxHashMap", "AHashMap"];
const COLLECTIONS: &[&str] = &[
    "Vec",
    "HashSet",
    "BTreeSet",
    "HashMap",
    "BTreeMap",
    "VecDeque",
    "IndexSet",
    "IndexMap",
    "FxHashSet",
    "FxHashMap",
    "SmallVec",
    "BinaryHeap",
];
const GUARDS: &[&str] = &["contains_key", "get", "get_mut", "entry"];

pub struct ReplacingCollectionMerge;

fn named_generic(view: &View, kind: u32, names: &[&str]) -> Option<u32> {
    let mut at = kind;
    while view.kind(at) == "reference_type" {
        at = view.field(at, "type")?;
    }
    let name = view.field(at, "type").filter(|_| view.kind(at) == "generic_type")?;
    let last = view.text(name).rsplit("::").next().unwrap_or_default();
    names.contains(&last).then_some(at)
}

/// Whether a type is a map whose values are collections, like `HashMap<K, Vec<V>>`.
fn collection_map(view: &View, kind: u32) -> bool {
    let Some(map) = named_generic(view, kind, MAPS) else {
        return false;
    };
    let values = view
        .field(map, "type_arguments")
        .and_then(|list| view.children(list).get(1).copied());
    values.is_some_and(|value| named_generic(view, value, COLLECTIONS).is_some())
}

/// The parameters, `let`s (in `function`) and struct fields (in the file) typed as maps of collections.
fn typed_names(view: &View, root: u32, kinds: &[&str]) -> HashSet<String> {
    let mut names = HashSet::new();
    for node in view.below(root) {
        if kinds.contains(&view.kind(node)) && view.field(node, "type").is_some_and(|kind| collection_map(view, kind)) {
            if let Some(pattern) = view.field(node, "pattern") {
                names.extend(bound(view, pattern));
            }
            if let Some(name) = view.field(node, "name") {
                names.insert(view.text(name).to_string());
            }
        }
    }
    names
}

fn is_collection_map(view: &View, target: u32, fields: &HashSet<String>) -> bool {
    match view.kind(target) {
        "identifier" => outer_function(view, target).is_some_and(|function| {
            typed_names(view, function, &["parameter", "let_declaration"]).contains(view.text(target))
        }),
        "field_expression" => view
            .field(target, "field")
            .is_some_and(|field| fields.contains(view.text(field))),
        _ => false,
    }
}

/// The value name of the `for (key, value) in ..` loop or `for_each(|(key, value)| ..)` callback around a call.
fn entry_value(view: &View, call: u32) -> Option<(String, u32)> {
    let mut at = view.parent(call);
    while let Some(node) = at {
        let pattern = match view.kind(node) {
            "for_expression" => view.field(node, "pattern"),
            "closure_expression" => view
                .field(node, "parameters")
                .and_then(|list| view.children(list).first().copied()),
            _ => None,
        };
        if let Some(pattern) = pattern.filter(|pattern| view.kind(*pattern) == "tuple_pattern") {
            let names = bound(view, pattern);
            return (names.len() == 2).then(|| (names[1].clone(), view.field(node, "body").unwrap_or(node)));
        }
        at = view.parent(node);
    }
    None
}

fn guarded(view: &View, body: u32, target: &str) -> bool {
    calls(view, body).into_iter().any(|call| {
        callee(view, call).is_some_and(|name| GUARDS.contains(&name))
            && receiver(view, call).is_some_and(|on| view.text(on) == target)
    })
}

/// Whether an `extend` fills a map just made empty (`HashMap::new()`, `default()`, `with_capacity(..)`) that nothing
/// wrote to before, not even an earlier pass of a loop, so there is nothing to replace.
fn first_fill(view: &View, target: u32, call: u32) -> bool {
    if view.kind(target) != "identifier" {
        return false;
    }
    let name = view.text(target);
    let Origin::Value(value) = origin(view, target, name) else {
        return false;
    };
    let made = view.text(value);
    let empty = made.ends_with("::new()") || made.ends_with("::default()") || made.contains("::with_capacity(");
    let (after, before) = (view.nodes[value as usize].end, view.nodes[call as usize].start);
    let written = outer_function(view, call)
        .map(|function| calls(view, function))
        .unwrap_or_default()
        .into_iter()
        .any(|other| {
            let start = view.nodes[other as usize].start;
            start > after && start < before && receiver(view, other).is_some_and(|on| view.text(on) == name)
        });
    empty && !written && !refilled(view, target, call, name)
}

/// Whether the loop makes the map anew or moves its entries out on a pass: `m = ..`, `take(&mut m)`, `m.clear()`.
fn emptied(view: &View, repeat: u32, name: &str) -> bool {
    view.below(repeat).any(|node| match view.kind(node) {
        "assignment_expression" => view.field(node, "left").is_some_and(|left| view.text(left) == name),
        "call_expression" => {
            let clears = matches!(callee(view, node), Some("clear" | "drain"))
                && receiver(view, node).is_some_and(|on| view.text(on) == name);
            let takes = callee(view, node) == Some("take")
                && arguments(view, node)
                    .iter()
                    .any(|argument| view.text(*argument) == format!("&mut {name}"));
            clears || takes
        }
        _ => false,
    })
}

/// Whether the call runs once at most: a `break` or `return` follows it in a block inside the loop.
fn leaves_after(view: &View, call: u32, repeat: u32) -> bool {
    let (mut at, mut inner_loop) = (call, false);
    while let Some(outer) = view.parent(at).filter(|_| at != repeat) {
        if view.kind(outer) == "block" {
            let later = view
                .children(outer)
                .iter()
                .filter(|child| view.nodes[**child as usize].start > view.nodes[at as usize].start);
            let leaves = later
                .map(|child| view.children(*child).first().copied().unwrap_or(*child))
                .any(|statement| {
                    matches!(view.kind(statement), "return_expression")
                        || view.kind(statement) == "break_expression" && !inner_loop
                });
            if leaves {
                return true;
            }
        }
        inner_loop |= outer != repeat
            && matches!(
                view.kind(outer),
                "for_expression" | "while_expression" | "loop_expression"
            );
        at = outer;
    }
    false
}

/// Whether a loop around the call fills a map made before it, so every pass after the first can replace keys.
fn refilled(view: &View, target: u32, call: u32, name: &str) -> bool {
    let mut at = view.parent(call);
    while let Some(node) = at.filter(|node| view.kind(*node) != "function_item") {
        let owner = view.parent(node).and_then(|list| view.parent(list));
        let each = view.kind(node) == "closure_expression"
            && owner.is_some_and(|owner| matches!(callee(view, owner), Some("for_each" | "try_for_each")));
        let repeats = each
            || matches!(
                view.kind(node),
                "for_expression" | "while_expression" | "loop_expression"
            );
        if repeats
            && !bound_within(view, node, target, name)
            && !emptied(view, node, name)
            && !leaves_after(view, call, node)
        {
            return true;
        }
        at = view.parent(node);
    }
    false
}

fn check_call(view: &View, call: u32, fields: &HashSet<String>, out: &mut Vec<Finding>) {
    let Some(target) = receiver(view, call) else { return };
    let name = callee(view, call).unwrap_or_default();
    if !matches!(name, "extend" | "insert") || !is_collection_map(view, target, fields) || in_test(view, call) {
        return;
    }
    let shown = view.text(target);
    if name == "extend" && (first_fill(view, target, call) || fresh_keys(view, call, shown)) {
        return;
    }
    if name == "extend" {
        let message = format!(
            "`{}` replaces the collection of every key `{shown}` already holds, so the values it had for that key are lost: merge per key with `{shown}.entry(key).or_default().extend(values)`.",
            view.text(call)
        );
        report(view, call, ID, message, out);
        return;
    }
    let used = view
        .parent(call)
        .is_some_and(|holder| view.kind(holder) != "expression_statement");
    let Some((value, body)) = entry_value(view, call) else {
        return;
    };
    let inserted = arguments(view, call)
        .get(1)
        .is_some_and(|argument| view.kind(*argument) == "identifier" && view.text(*argument) == value);
    let fresh = || fresh_keys(view, call, shown);
    if used || !inserted || guarded(view, body, shown) || !reads(view, call, &value) || fresh() {
        return;
    }
    let message = format!(
        "`{}` replaces the collection a key of `{shown}` already holds with the one from the other map: merge per key with `{shown}.entry(key).or_default().extend({value})`.",
        view.text(call)
    );
    report(view, call, ID, message, out);
}

impl crate::engine::FileRule for ReplacingCollectionMerge {
    fn id(&self) -> &'static str {
        ID
    }
    fn check(&self, file: &SourceFile, out: &mut Vec<Finding>) {
        let view = View::of(file);
        let fields = typed_names(&view, 0, &["field_declaration"]);
        for call in calls(&view, 0) {
            check_call(&view, call, &fields, out);
        }
    }
}
