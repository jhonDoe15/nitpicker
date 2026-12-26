//! The names of one function whose value the condition rules must not carry from one read to the next: a name the
//! function binds more than once, a `mut` binding, one that holds `&mut`, `*mut` or interior mutability, and one
//! written or borrowed `mut` through. Every other binding cannot change, which the compiler guarantees.
use crate::engine::source::{SourceFile, named_children, walk};
use std::collections::{HashMap, HashSet};
use tree_sitter::Node;

const BINDERS: &[&str] = &[
    "let_declaration",
    "parameter",
    "for_expression",
    "let_condition",
    "match_arm",
    "closure_parameters",
];
const SHARED_WRITES: &[&str] = &["&mut", "*mut", "*const", "Cell<", "Atomic", "Mutex<", "RwLock<"];

#[derive(Default)]
struct Found {
    bound: HashMap<String, usize>,
    written: HashSet<String>,
}

pub fn names(file: &SourceFile, function: Node) -> HashSet<String> {
    let mut found = Found::default();
    walk(function, |node| match node.kind() {
        kind if BINDERS.contains(&kind) => bind(file, node, &mut found),
        "self_parameter" if file.text_of(node).contains("mut") => {
            found.written.insert("self".to_string());
        }
        "assignment_expression" | "compound_assignment_expr" => {
            write(file, node.child_by_field_name("left"), &mut found);
        }
        "reference_expression" if mutable(node) => write(file, node.child_by_field_name("value"), &mut found),
        _ => {}
    });
    let repeated = found
        .bound
        .into_iter()
        .filter(|(_, count)| *count > 1)
        .map(|(name, _)| name);
    found.written.into_iter().chain(repeated).collect()
}

fn mutable(node: Node) -> bool {
    named_children(node)
        .iter()
        .any(|child| child.kind() == "mutable_specifier")
}

fn bind(file: &SourceFile, node: Node, found: &mut Found) {
    let pattern = if node.kind() == "closure_parameters" {
        Some(node)
    } else {
        node.child_by_field_name("pattern")
    };
    let Some(pattern) = pattern else { return };
    let guard = pattern.child_by_field_name("condition").map(|condition| condition.id());
    let typed = node.child_by_field_name("type").map(|written| file.text_of(written));
    let borrowed = node.child_by_field_name("value").is_some_and(|value| {
        let text = file.text_of(value);
        text.starts_with("&mut ") || text.contains("_mut(")
    });
    let shared = typed.is_some_and(|text| SHARED_WRITES.iter().any(|mark| text.contains(mark)));
    let mut changes = mutable(node) || borrowed || shared;
    let mut bound = Vec::new();
    walk(pattern, |leaf| match leaf.kind() {
        _ if within(leaf, guard) => {}
        "identifier" | "shorthand_field_identifier" => bound.push(file.text_of(leaf).to_string()),
        "mutable_specifier" => changes = true,
        _ => {}
    });
    for name in bound {
        if changes {
            found.written.insert(name.clone());
        }
        *found.bound.entry(name).or_default() += 1;
    }
}

fn within(node: Node, ancestor: Option<usize>) -> bool {
    let mut at = Some(node);
    while let Some(here) = at {
        if Some(here.id()) == ancestor {
            return true;
        }
        at = crate::engine::source::parent(here);
    }
    false
}

fn write(file: &SourceFile, target: Option<Node>, found: &mut Found) {
    let mut at = target;
    while let Some(node) = at {
        at = match node.kind() {
            "identifier" | "self" => {
                found.written.insert(file.text_of(node).to_string());
                None
            }
            "field_expression" => node.child_by_field_name("value"),
            _ => node.named_child(0),
        };
    }
}
