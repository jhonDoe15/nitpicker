//! `no-replacing-collection-merge` (#2209): a map whose values are collections, merged by `extend` or by an
//! unguarded `insert` of the values of another map, so a key both hold loses the values it had.
use crate::engine::finding::Finding;
use crate::engine::source::{SourceFile, named_children, parent, walk};
use crate::rust::rules::support::{Origin, origin, arguments, bound, callee, calls, in_test, outer_function, reads, receiver, report};
use std::collections::HashSet;
use tree_sitter::Node;

pub const ID: &str = "no-replacing-collection-merge";
const MAPS: &[&str] = &["HashMap", "BTreeMap", "IndexMap", "FxHashMap", "AHashMap"];
const COLLECTIONS: &[&str] = &["Vec", "HashSet", "BTreeSet", "HashMap", "BTreeMap", "VecDeque", "IndexSet", "IndexMap", "FxHashSet", "FxHashMap", "SmallVec", "BinaryHeap"];
const GUARDS: &[&str] = &["contains_key", "get", "get_mut", "entry"];

pub struct ReplacingCollectionMerge;

fn named_generic<'t>(file: &SourceFile, kind: Node<'t>, names: &[&str]) -> Option<Node<'t>> {
    let mut at = kind;
    while at.kind() == "reference_type" {
        at = at.child_by_field_name("type")?;
    }
    let name = at.child_by_field_name("type").filter(|_| at.kind() == "generic_type")?;
    let last = file.text_of(name).rsplit("::").next().unwrap_or_default();
    names.contains(&last).then_some(at)
}

/// Whether a type is a map whose values are collections, like `HashMap<K, Vec<V>>`.
fn collection_map(file: &SourceFile, kind: Node) -> bool {
    let Some(map) = named_generic(file, kind, MAPS) else { return false };
    let values = map.child_by_field_name("type_arguments").map(named_children).unwrap_or_default();
    values.get(1).is_some_and(|value| named_generic(file, *value, COLLECTIONS).is_some())
}

/// The parameters, `let`s (in `function`) and struct fields (in the file) typed as maps of collections.
fn typed_names(file: &SourceFile, root: Node, kinds: &[&str]) -> HashSet<String> {
    let mut names = HashSet::new();
    walk(root, |node| {
        if kinds.contains(&node.kind()) && node.child_by_field_name("type").is_some_and(|kind| collection_map(file, kind)) {
            if let Some(pattern) = node.child_by_field_name("pattern") {
                names.extend(bound(file, pattern));
            }
            if let Some(name) = node.child_by_field_name("name") {
                names.insert(file.text_of(name).to_string());
            }
        }
    });
    names
}

fn is_collection_map(file: &SourceFile, target: Node, fields: &HashSet<String>) -> bool {
    match target.kind() {
        "identifier" => outer_function(target).is_some_and(|function| typed_names(file, function, &["parameter", "let_declaration"]).contains(file.text_of(target))),
        "field_expression" => target.child_by_field_name("field").is_some_and(|field| fields.contains(file.text_of(field))),
        _ => false,
    }
}

/// The value name of the `for (key, value) in ..` loop or `for_each(|(key, value)| ..)` callback around a call.
fn entry_value<'t>(file: &SourceFile, call: Node<'t>) -> Option<(String, Node<'t>)> {
    let mut at = parent(call);
    while let Some(node) = at {
        let pattern = match node.kind() {
            "for_expression" => node.child_by_field_name("pattern"),
            "closure_expression" => node.child_by_field_name("parameters").and_then(|list| list.named_child(0)),
            _ => None,
        };
        if let Some(pattern) = pattern.filter(|pattern| pattern.kind() == "tuple_pattern") {
            let names = bound(file, pattern);
            return (names.len() == 2).then(|| (names[1].clone(), node.child_by_field_name("body").unwrap_or(node)));
        }
        at = parent(node);
    }
    None
}

fn guarded(file: &SourceFile, body: Node, target: &str) -> bool {
    calls(body).into_iter().any(|call| callee(file, call).is_some_and(|name| GUARDS.contains(&name)) && receiver(call).is_some_and(|on| file.text_of(on) == target))
}

/// Whether an `extend` fills a map just made empty (`HashMap::new()`, `default()`, `with_capacity(..)`) that nothing
/// wrote to before, so there is nothing to replace.
fn first_fill(file: &SourceFile, target: Node, call: Node) -> bool {
    if target.kind() != "identifier" {
        return false;
    }
    let name = file.text_of(target);
    let Origin::Value(value) = origin(file, target, name) else { return false };
    let made = file.text_of(value);
    let empty = made.ends_with("::new()") || made.ends_with("::default()") || made.contains("::with_capacity(");
    let written = outer_function(call).map(calls).unwrap_or_default().into_iter().any(|other| {
        other.start_byte() > value.end_byte() && other.start_byte() < call.start_byte() && receiver(other).is_some_and(|on| file.text_of(on) == name)
    });
    empty && !written
}

fn check_call(file: &SourceFile, call: Node, fields: &HashSet<String>, out: &mut Vec<Finding>) {
    let Some(target) = receiver(call) else { return };
    let name = callee(file, call).unwrap_or_default();
    if !matches!(name, "extend" | "insert") || !is_collection_map(file, target, fields) || in_test(file, call) {
        return;
    }
    let shown = file.text_of(target);
    if name == "extend" && first_fill(file, target, call) {
        return;
    }
    if name == "extend" {
        let message = format!("`{}` replaces the collection of every key `{shown}` already holds, so the values it had for that key are lost: merge per key with `{shown}.entry(key).or_default().extend(values)`.", file.text_of(call));
        report(file, call, ID, message, out);
        return;
    }
    let used = parent(call).is_some_and(|holder| holder.kind() != "expression_statement");
    let Some((value, body)) = entry_value(file, call) else { return };
    let inserted = arguments(call).get(1).is_some_and(|argument| argument.kind() == "identifier" && file.text_of(*argument) == value);
    if used || !inserted || guarded(file, body, shown) || !reads(file, call, &value) {
        return;
    }
    let message = format!("`{}` replaces the collection a key of `{shown}` already holds with the one from the other map: merge per key with `{shown}.entry(key).or_default().extend({value})`.", file.text_of(call));
    report(file, call, ID, message, out);
}

impl crate::engine::FileRule for ReplacingCollectionMerge {
    fn id(&self) -> &'static str {
        ID
    }
    fn check(&self, file: &SourceFile, out: &mut Vec<Finding>) {
        let fields = typed_names(file, file.tree.root_node(), &["field_declaration"]);
        for call in calls(file.tree.root_node()) {
            check_call(file, call, &fields, out);
        }
    }
}
