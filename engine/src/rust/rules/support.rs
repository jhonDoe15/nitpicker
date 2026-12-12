//! What the built-in Rust rules share: where test code starts, calls by name, names a node reads, and findings.
use crate::engine::finding::Finding;
use crate::engine::source::{SourceFile, named_children, parent, walk};
use tree_sitter::Node;

/// Kinds that open a loop body or an iteration callback.
pub const LOOPS: &[&str] = &["for_expression", "while_expression", "loop_expression"];

/// Iterator adapters whose closure runs once per element.
pub const PER_ELEMENT: &[&str] = &["for_each", "map", "filter", "filter_map", "flat_map", "find", "find_map", "any", "all", "position", "try_for_each", "fold", "inspect", "take_while", "skip_while", "map_while", "partition", "retain"];

/// Whether the file is test code by its name: `tests.rs`, `test.rs`, `*_test.rs` or `*_tests.rs`. Folders are not
/// read, since the path may lie under any folder; callers leave out `tests/` and `benches/` themselves.
fn test_path(path: &str) -> bool {
    let name = path.rsplit(['/', '\\']).next().unwrap_or_default();
    matches!(name, "tests.rs" | "test.rs") || name.ends_with("_test.rs") || name.ends_with("_tests.rs")
}

/// Whether the node sits in test code: a test file, or an item marked `#[test]` or `#[cfg(test)]`.
pub fn in_test(file: &SourceFile, node: Node) -> bool {
    if test_path(&file.path) {
        return true;
    }
    let mut at = Some(node);
    while let Some(item) = at {
        if matches!(item.kind(), "function_item" | "mod_item" | "impl_item") && crate::rust::is_test(&crate::rust::attributes(file, item)) {
            return true;
        }
        at = parent(item);
    }
    false
}

/// The name a call calls: the method of `a.b(..)`, the last part of `a::b(..)` or the function of `b(..)`.
pub fn callee<'f>(file: &'f SourceFile, call: Node) -> Option<&'f str> {
    let function = call.child_by_field_name("function")?;
    match function.kind() {
        "field_expression" => function.child_by_field_name("field").map(|field| file.text_of(field)),
        "scoped_identifier" => function.child_by_field_name("name").map(|name| file.text_of(name)),
        "identifier" => Some(file.text_of(function)),
        "generic_function" => function.child_by_field_name("function").and_then(|inner| match inner.kind() {
            "field_expression" => inner.child_by_field_name("field").map(|field| file.text_of(field)),
            "scoped_identifier" => inner.child_by_field_name("name").map(|name| file.text_of(name)),
            _ => Some(file.text_of(inner)),
        }),
        _ => None,
    }
}

/// The receiver of a method call `a.b(..)`.
pub fn receiver(call: Node) -> Option<Node> {
    let function = call.child_by_field_name("function")?;
    let function = if function.kind() == "generic_function" { function.child_by_field_name("function")? } else { function };
    (function.kind() == "field_expression").then(|| function.child_by_field_name("value")).flatten()
}

/// The argument expressions of a call.
pub fn arguments(call: Node) -> Vec<Node> {
    call.child_by_field_name("arguments").map(named_children).unwrap_or_default()
}

/// Whether a node reads a name: an identifier with that text anywhere in it, macro arguments included.
pub fn reads(file: &SourceFile, node: Node, name: &str) -> bool {
    let mut found = false;
    walk(node, |inner| found |= inner.kind() == "identifier" && file.text_of(inner) == name);
    found
}

/// The names a pattern binds.
pub fn bound(file: &SourceFile, pattern: Node) -> Vec<String> {
    let mut names = Vec::new();
    walk(pattern, |inner| {
        let field = parent(inner).and_then(|outer| (outer.kind() == "field_pattern").then_some(outer));
        if inner.kind() == "identifier" && field.is_none_or(|outer| outer.child_by_field_name("name") != Some(inner) || outer.named_child_count() == 1) {
            names.push(file.text_of(inner).to_string());
        }
        if inner.kind() == "shorthand_field_identifier" {
            names.push(file.text_of(inner).to_string());
        }
    });
    names
}

/// The text of a node with a leading `&`, `&mut` or `*` and `.iter()`-like calls taken off: the collection a
/// scan or loop walks.
pub fn collection<'f>(file: &'f SourceFile, node: Node) -> &'f str {
    let mut at = node;
    loop {
        match at.kind() {
            "reference_expression" | "unary_expression" | "parenthesized_expression" => match at.named_child(at.named_child_count().saturating_sub(1) as u32) {
                Some(inner) => at = inner,
                None => break,
            },
            "call_expression" if matches!(callee(file, at), Some("iter" | "iter_mut" | "into_iter" | "values" | "keys" | "clone")) && arguments(at).is_empty() => match receiver(at) {
                Some(inner) => at = inner,
                None => break,
            },
            _ => break,
        }
    }
    file.text_of(at)
}

/// Every call in a node, itself included, in document order.
pub fn calls(node: Node) -> Vec<Node> {
    let mut found = Vec::new();
    walk(node, |inner| {
        if inner.kind() == "call_expression" {
            found.push(inner);
        }
    });
    found
}

pub fn report(file: &SourceFile, node: Node, rule: &str, message: String, out: &mut Vec<Finding>) {
    let start = node.start_byte();
    let line_start = file.text[..start].rfind('\n').map_or(0, |at| at + 1);
    let column = file.text.get(line_start..start).unwrap_or_default().encode_utf16().count() + 1;
    out.push(Finding { file: file.path.clone(), line: file.line(node), column, rule: rule.to_string(), message, symbol: None, priority: None, arguments: None, end: None });
}

/// Where a name a node reads comes from.
pub enum Origin<'t> {
    /// A parameter of the function.
    Parameter,
    /// A `let`, `if let`, `while let`, `for`, `match` or closure parameter, with the value it was taken from (for a
    /// closure parameter: what the closure's method is called on).
    Value(Node<'t>),
    Unknown,
}

/// The function item around a node, closures passed over.
pub fn outer_function(node: Node) -> Option<Node> {
    let mut at = Some(node);
    while let Some(item) = at {
        if item.kind() == "function_item" {
            return Some(item);
        }
        at = parent(item);
    }
    None
}

fn holder_value<'t>(holder: Node<'t>) -> Option<Node<'t>> {
    match holder.kind() {
        "let_declaration" | "let_condition" => holder.child_by_field_name("value"),
        "for_expression" => holder.child_by_field_name("value"),
        "match_arm" => parent(holder).and_then(parent).and_then(|outer| outer.child_by_field_name("value")),
        "closure_parameters" => parent(holder).and_then(parent).and_then(|list| (list.kind() == "arguments").then(|| parent(list)).flatten()).and_then(receiver),
        _ => None,
    }
}

/// The last binding of `name` in the function around `used` that starts before it.
pub fn origin<'t>(file: &SourceFile, used: Node<'t>, name: &str) -> Origin<'t> {
    let Some(function) = outer_function(used) else { return Origin::Unknown };
    let mut found: Option<(Node<'t>, bool)> = None;
    walk(function, |node| {
        if node.start_byte() >= used.start_byte() {
            return;
        }
        let pattern = match node.kind() {
            "parameter" if parent(node).and_then(parent) == Some(function) => node.child_by_field_name("pattern").map(|pattern| (pattern, true)),
            "let_declaration" | "let_condition" | "for_expression" => node.child_by_field_name("pattern").map(|pattern| (pattern, false)),
            "match_arm" => node.child_by_field_name("pattern").map(|pattern| (pattern, false)),
            "closure_parameters" => Some((node, false)),
            _ => None,
        };
        if let Some((pattern, parameter)) = pattern {
            if bound(file, pattern).iter().any(|bound| bound == name) {
                found = Some((if parameter { pattern } else { node }, parameter));
            }
        }
    });
    match found {
        Some((_, true)) => Origin::Parameter,
        Some((holder, false)) => holder_value(holder).map_or(Origin::Unknown, Origin::Value),
        None => Origin::Unknown,
    }
}
