//! The structure facts of each Rust `fn` (free functions, and methods in `impl` and `trait` blocks): size,
//! parameters (without `self`), statements, control nesting, cyclomatic and cognitive complexity. A closure counts in the function
//! it is written in; a `fn` written inside another is a function of its own, named after the one around it.
//! Functions in a `#[cfg(test)]` module or file (`#![cfg(test)]`) or marked as tests are test code. Branches and
//! closures inside the arguments of a macro called with `(..)` or `[..]` count when the arguments read as expressions.
//! `select!` and `select_biased!` count like a `match` with the same branches.
mod counter;

use crate::engine::source::{SourceFile, named_children};
use counter::Counter;
use serde::Serialize;
use tree_sitter::Node;

#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Function {
    pub source: String,
    pub function: String,
    pub start: u32,
    pub end: u32,
    pub lines: u32,
    pub parameters: u32,
    pub statements: u32,
    pub max_control_nesting: u32,
    pub cyclomatic: u32,
    pub cognitive: u32,
    pub test: bool,
    /// The byte the `fn` starts at.
    #[serde(skip)]
    pub at: usize,
}

const SKIPPED: &[&str] = &[
    "line_comment",
    "block_comment",
    "attribute_item",
    "inner_attribute_item",
];
const NESTED_ITEMS: &[&str] = &[
    "function_item",
    "impl_item",
    "trait_item",
    "mod_item",
    "macro_definition",
];

/// Every function of the file, in the order they start.
pub fn functions(file: &SourceFile) -> Vec<Function> {
    functions_in(file, false)
}

/// Every function of a file, all of them test code when the file is (see `test_modules::TestModules`).
pub fn functions_in(file: &SourceFile, test_file: bool) -> Vec<Function> {
    let mut found = Vec::new();
    let root = file.tree.root_node();
    items(file, root, "", test_file || inner_test(file, root), &mut found);
    found.sort_by_key(|function| (function.start, function.end));
    found
}

fn joined(prefix: &str, name: &str) -> String {
    if prefix.is_empty() {
        name.to_string()
    } else {
        format!("{prefix}::{name}")
    }
}

/// Whether the module or file whose items `holder` holds is marked as test code by an inner attribute.
pub(in crate::rust) fn inner_test(file: &SourceFile, holder: Node) -> bool {
    let inner: Vec<&str> = named_children(holder)
        .into_iter()
        .filter(|item| item.kind() == "inner_attribute_item")
        .map(|item| file.text_of(item))
        .collect();
    super::is_test(&inner)
}

/// The type an `impl` block is for, without the generic arguments of a plain path: `Cache` for `impl<T> Cache<T>`,
/// `dyn Shape` for `impl dyn Shape`.
fn impl_name(file: &SourceFile, item: Node) -> String {
    let written = item
        .child_by_field_name("type")
        .map_or("impl", |kind| file.text_of(kind));
    let flat = written.split_whitespace().collect::<Vec<_>>().join(" ");
    match flat.split('<').next() {
        Some(plain) if !plain.trim().is_empty() => plain.trim().to_string(),
        _ => flat,
    }
}

/// The functions of the items directly under `holder` and below them.
fn items(file: &SourceFile, holder: Node, prefix: &str, test: bool, found: &mut Vec<Function>) {
    for item in named_children(holder) {
        item_functions(file, item, prefix, test, found);
    }
}

fn item_functions(file: &SourceFile, item: Node, prefix: &str, test: bool, found: &mut Vec<Function>) {
    let test = test || super::is_test(&super::attributes(file, item));
    let name = |field: &str| {
        item.child_by_field_name(field)
            .map_or_else(String::new, |name| file.text_of(name).to_string())
    };
    let body = item.child_by_field_name("body");
    match item.kind() {
        "function_item" => function(file, item, &joined(prefix, &name("name")), test, found),
        "mod_item" | "trait_item" => {
            if let Some(body) = body {
                items(
                    file,
                    body,
                    &joined(prefix, &name("name")),
                    test || inner_test(file, body),
                    found,
                );
            }
        }
        "impl_item" => {
            if let Some(body) = body {
                items(file, body, &joined(prefix, &impl_name(file, item)), test, found);
            }
        }
        _ => {}
    }
}

fn function(file: &SourceFile, item: Node, name: &str, test: bool, found: &mut Vec<Function>) {
    let parameters = item.child_by_field_name("parameters").map_or(0, |list| {
        named_children(list)
            .iter()
            .filter(|node| !SKIPPED.contains(&node.kind()) && !is_receiver(**node))
            .count() as u32
    });
    let mut counter = Counter {
        text: &file.text,
        shift: 0,
        nested: Vec::new(),
        cyclomatic: 1,
        cognitive: 0,
        statements: 0,
        max_control: 0,
    };
    if let Some(body) = item.child_by_field_name("body") {
        counter.visit(body, counter::Depth::default(), None);
    }
    let (start, end) = (item.start_position().row as u32 + 1, item.end_position().row as u32 + 1);
    found.push(Function {
        source: file.path.clone(),
        function: name.to_string(),
        start,
        end,
        lines: end - start + 1,
        parameters,
        statements: counter.statements,
        max_control_nesting: counter.max_control,
        cyclomatic: counter.cyclomatic,
        cognitive: counter.cognitive,
        test,
        at: item.start_byte(),
    });
    let nested = std::mem::take(&mut counter.nested);
    for item in nested {
        item_functions(file, item, name, test, found);
    }
}

fn is_receiver(node: Node) -> bool {
    node.kind() == "self_parameter"
        || node
            .child_by_field_name("pattern")
            .is_some_and(|pattern| pattern.kind() == "self")
}
