//! The variables a function binds, and where a name reads one of them instead of a path.
use crate::engine::source::{SourceFile, ancestor, parent, walk};
use std::collections::HashMap;
use std::ops::Range;
use tree_sitter::Node;

/// Kinds that hold a condition or a guard, whose names are visible to the end of the node's last part.
const CONDITIONS: &[&str] = &["let_chain", "match_pattern"];

/// The names each function asked about binds, by the byte the function starts at, with where each is visible.
pub(super) type Held = HashMap<usize, HashMap<String, Vec<Range<usize>>>>;

/// Whether a variable of the function around the node (a parameter, `let`, `for`, `match` arm or closure parameter)
/// is bound to `name` where the node stands: such a name is a value, not a path, and stays unresolved.
pub(super) fn bound_locally(file: &SourceFile, held: &mut Held, node: Node, name: &str) -> bool {
    let Some(function) = ancestor(node, &["function_item"]) else {
        return false;
    };
    let names = held.entry(function.start_byte()).or_insert_with(|| {
        let mut names: HashMap<_, Vec<_>> = HashMap::new();
        for (scope, bound) in bindings(file, function) {
            names.entry(bound.to_string()).or_default().push(scope);
        }
        names
    });
    let at = node.start_byte();
    names
        .get(name)
        .is_some_and(|scopes| scopes.iter().any(|scope| scope.contains(&at)))
}

pub(in crate::rust) fn bindings<'f>(file: &'f SourceFile, function: Node) -> Vec<(Range<usize>, &'f str)> {
    let mut found = Vec::new();
    walk(function, |holder| {
        let Some(scope) = visible_in(holder) else { return };
        if let Some(pattern) = pattern_of(holder) {
            walk(pattern, |leaf| {
                let name = file.text_of(leaf);
                if name != "None" && binds(leaf, pattern) {
                    found.push((scope.clone(), name));
                }
            });
        }
    });
    found
}

fn pattern_of(holder: Node) -> Option<Node> {
    if holder.kind() == "closure_parameters" {
        Some(holder)
    } else {
        holder.child_by_field_name("pattern")
    }
}

/// Where the names a node binds can be read, `None` for a node that binds none.
fn visible_in(holder: Node) -> Option<Range<usize>> {
    match holder.kind() {
        "let_declaration" => Some(holder.end_byte()..parent(holder)?.end_byte()),
        "let_condition" => {
            let mut outer = parent(holder)?;
            while CONDITIONS.contains(&outer.kind()) {
                outer = parent(outer)?;
            }
            let last = outer.child_by_field_name("consequence").unwrap_or(outer);
            Some(holder.end_byte()..last.end_byte())
        }
        "for_expression" => Some(holder.child_by_field_name("body")?.byte_range()),
        "match_arm" => Some(holder.byte_range()),
        "closure_parameters" => Some(parent(holder)?.byte_range()),
        "parameter" => Some(parent(parent(holder)?)?.byte_range()),
        _ => None,
    }
}

/// Whether a leaf of a pattern binds its name: not a constructor (`Some(..)`, `None`), a path segment or a name in the
/// guard of a `match` arm.
fn binds(leaf: Node, pattern: Node) -> bool {
    if leaf.kind() == "shorthand_field_identifier" {
        return true;
    }
    let Some(outer) = parent(leaf).filter(|_| leaf.kind() == "identifier") else {
        return false;
    };
    let names = outer.kind().starts_with("scoped_") || outer.child_by_field_name("type") == Some(leaf);
    let guard = pattern
        .child_by_field_name("condition")
        .filter(|_| pattern.kind() == "match_pattern");
    !names && !guard.is_some_and(|guard| guard.byte_range().contains(&leaf.start_byte()))
}
