//! The structure facts of each Rust `fn` (free functions, and methods in `impl` and `trait` blocks): size,
//! parameters, statements, control nesting, cyclomatic and cognitive complexity. A closure counts in the function
//! it is written in; a `fn` written inside another is a function of its own, named after the one around it.
//! Functions in a `#[cfg(test)]` module or file (`#![cfg(test)]`) or marked as tests are test code. Branches and
//! closures inside the arguments of a macro called with `(..)` or `[..]` count when the arguments read as expressions.
use crate::engine::source::{SourceFile, named_children};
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

const SKIPPED: &[&str] = &["line_comment", "block_comment", "attribute_item", "inner_attribute_item"];
const LOOPS: &[&str] = &["for_expression", "while_expression", "loop_expression"];
const NESTED_ITEMS: &[&str] = &["function_item", "impl_item", "trait_item", "mod_item", "macro_definition"];

/// Every function of the file, in the order they start.
pub fn functions(file: &SourceFile) -> Vec<Function> {
    functions_in(file, false)
}

/// Every function of a file, all of them test code when the file is (see `TestModules`).
pub fn functions_in(file: &SourceFile, test_file: bool) -> Vec<Function> {
    let mut found = Vec::new();
    let root = file.tree.root_node();
    items(file, root, "", test_file || inner_test(file, root), &mut found);
    found.sort_by_key(|function| (function.start, function.end));
    found
}

fn joined(prefix: &str, name: &str) -> String {
    if prefix.is_empty() { name.to_string() } else { format!("{prefix}::{name}") }
}

/// Whether the module or file whose items `holder` holds is marked as test code by an inner attribute.
fn inner_test(file: &SourceFile, holder: Node) -> bool {
    let inner: Vec<&str> = named_children(holder).into_iter().filter(|item| item.kind() == "inner_attribute_item").map(|item| file.text_of(item)).collect();
    super::is_test(&inner)
}

/// The type an `impl` block is for, without the generic arguments of a plain path: `Cache` for `impl<T> Cache<T>`,
/// `dyn Shape` for `impl dyn Shape`.
fn impl_name(file: &SourceFile, item: Node) -> String {
    let written = item.child_by_field_name("type").map_or("impl", |kind| file.text_of(kind));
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
    let name = |field: &str| item.child_by_field_name(field).map_or_else(String::new, |name| file.text_of(name).to_string());
    let body = item.child_by_field_name("body");
    match item.kind() {
        "function_item" => function(file, item, &joined(prefix, &name("name")), test, found),
        "mod_item" | "trait_item" => {
            if let Some(body) = body {
                items(file, body, &joined(prefix, &name("name")), test || inner_test(file, body), found);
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
    let parameters = item.child_by_field_name("parameters").map_or(0, |list| named_children(list).iter().filter(|node| !SKIPPED.contains(&node.kind())).count() as u32);
    let mut counter = Counter { text: &file.text, shift: 0, nested: Vec::new(), cyclomatic: 1, cognitive: 0, statements: 0, max_control: 0 };
    if let Some(body) = item.child_by_field_name("body") {
        counter.visit(body, 0, 0, None);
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

struct Counter<'t> {
    text: &'t str,
    /// How far the offsets of the tree being counted lie from the file's: not zero inside macro arguments.
    shift: isize,
    nested: Vec<Node<'t>>,
    cyclomatic: u32,
    cognitive: u32,
    statements: u32,
    max_control: u32,
}

fn logical(node: Node) -> Option<&'static str> {
    if node.kind() != "binary_expression" {
        return None;
    }
    node.child_by_field_name("operator").map(super::tree::kind).filter(|operator| matches!(*operator, "&&" | "||"))
}

impl<'t> Counter<'t> {
    fn children(&mut self, node: Node<'t>, nesting: u32, control: u32) {
        let operator = logical(node);
        for child in named_children(node) {
            self.visit(child, nesting, control, operator);
        }
    }

    fn control(&mut self, control: u32) -> u32 {
        self.max_control = self.max_control.max(control + 1);
        control + 1
    }

    /// `nesting` is the cognitive nesting level; `control` how many control structures hold the node.
    fn visit(&mut self, node: Node<'t>, nesting: u32, control: u32, parent: Option<&'static str>) {
        let kind = node.kind();
        if NESTED_ITEMS.contains(&kind) {
            self.nested.push(node);
            return;
        }
        if SKIPPED.contains(&kind) {
            return;
        }
        if kind == "block" {
            self.statements += named_children(node).iter().filter(|child| !SKIPPED.contains(&child.kind())).count() as u32;
        }
        match kind {
            "if_expression" => self.branch(node, nesting, control, false),
            "match_expression" => {
                self.cognitive += 1 + nesting;
                let inner = self.control(control);
                for child in named_children(node) {
                    if child.kind() == "match_block" {
                        self.arms(child, nesting + 1, inner);
                    } else {
                        self.visit(child, nesting, control, None);
                    }
                }
            }
            _ if LOOPS.contains(&kind) => {
                self.cognitive += 1 + nesting;
                self.cyclomatic += 1;
                let inner = self.control(control);
                for child in named_children(node) {
                    if child.kind() == "block" { self.visit(child, nesting + 1, inner, None) } else { self.visit(child, nesting, control, None) }
                }
            }
            "closure_expression" => self.children(node, nesting + 1, control),
            "parenthesized_expression" => {
                for child in named_children(node) {
                    self.visit(child, nesting, control, parent);
                }
            }
            "macro_invocation" => self.arguments(node, nesting, control),
            "let_declaration" if node.child_by_field_name("alternative").is_some() => {
                self.cyclomatic += 1;
                self.cognitive += 1;
                for child in named_children(node) {
                    let inner = if child.kind() == "block" { nesting + 1 } else { nesting };
                    self.visit(child, inner, control, None);
                }
            }
            "break_expression" | "continue_expression" => {
                self.cognitive += u32::from(named_children(node).iter().any(|child| child.kind() == "label"));
                self.children(node, nesting, control);
            }
            "let_chain" => {
                let ands = crate::engine::source::children(node).iter().filter(|child| child.kind() == "&&").count() as u32;
                self.cyclomatic += ands;
                self.cognitive += u32::from(ands > 0);
                self.children(node, nesting, control);
            }
            _ => {
                if let Some(operator) = logical(node) {
                    self.cyclomatic += 1;
                    self.cognitive += u32::from(parent != Some(operator));
                }
                self.children(node, nesting, control);
            }
        }
    }

    /// The branches inside a macro's arguments, when they read as expressions.
    fn arguments(&mut self, node: Node<'t>, nesting: u32, control: u32) {
        let Some(tokens) = named_children(node).into_iter().find(|kid| kid.kind() == "token_tree") else { return };
        let at = |byte: usize| (byte as isize + self.shift).max(0) as usize;
        let Some((tree, shift)) = super::tree::macro_arguments(self.text, at(tokens.start_byte()), at(tokens.end_byte())) else { return };
        let Some(array) = super::tree::array_of(&tree) else { return };
        let mut inner = Counter { text: self.text, shift, nested: Vec::new(), cyclomatic: 0, cognitive: 0, statements: 0, max_control: self.max_control };
        inner.children(array, nesting, control);
        self.cyclomatic += inner.cyclomatic;
        self.cognitive += inner.cognitive;
        self.statements += inner.statements;
        self.max_control = inner.max_control;
    }

    /// An `if`, or an `else if` (`chained`): the `else if` and `else` add one each without nesting.
    fn branch(&mut self, node: Node<'t>, nesting: u32, control: u32, chained: bool) {
        self.cyclomatic += 1;
        self.cognitive += if chained { 1 } else { 1 + nesting };
        let inner = if chained { control } else { self.control(control) };
        let outer = if chained { control.saturating_sub(1) } else { control };
        if let Some(condition) = node.child_by_field_name("condition") {
            self.visit(condition, nesting, outer, None);
        }
        if let Some(consequence) = node.child_by_field_name("consequence") {
            self.visit(consequence, nesting + 1, inner, None);
        }
        let Some(otherwise) = node.child_by_field_name("alternative") else { return };
        for child in named_children(otherwise) {
            match child.kind() {
                "if_expression" => self.branch(child, nesting, inner, true),
                "block" => {
                    self.cognitive += 1;
                    self.visit(child, nesting + 1, inner, None);
                }
                _ => self.visit(child, nesting, outer, None),
            }
        }
    }

    /// Each arm past the first is one more path; a guard is one more.
    fn arms(&mut self, block: Node<'t>, nesting: u32, control: u32) {
        let mut first = true;
        for arm in named_children(block) {
            if arm.kind() != "match_arm" {
                self.visit(arm, nesting, control, None);
                continue;
            }
            self.cyclomatic += u32::from(!first);
            first = false;
            let guarded = arm.child_by_field_name("pattern").is_some_and(|pattern| pattern.child_by_field_name("condition").is_some());
            self.cyclomatic += u32::from(guarded);
            self.children(arm, nesting, control);
        }
    }
}

/// The files of modules that a `#[cfg(test)] mod name;` declares in another file (`name.rs` or `name/mod.rs` next
/// to the declaring module, or the file a `#[path = ".."]` beside it names), and everything below them.
#[derive(Default)]
pub struct TestModules(Vec<std::path::PathBuf>);

impl TestModules {
    pub fn of(paths: &[std::path::PathBuf]) -> TestModules {
        static DECLARED: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
            let path = r#"(?:#\[\s*path\s*=\s*"([^"]+)"\s*\]\s*)?"#;
            let test = r"#\[\s*cfg\s*\(\s*test\s*\)\s*\]\s*";
            regex::Regex::new(&format!(r"{path}{test}{path}(?:pub(?:\s*\([^)]*\))?\s+)?mod\s+(?:r#)?(\w+)\s*;")).expect("regex")
        });
        let mut found = Vec::new();
        for path in paths {
            let Ok(text) = std::fs::read_to_string(path) else { continue };
            let Some(folder) = path.parent() else { continue };
            let stem = path.file_stem().and_then(|stem| stem.to_str()).unwrap_or_default();
            let folder = if matches!(stem, "mod" | "lib" | "main") { folder.to_path_buf() } else { folder.join(stem) };
            for declared in DECLARED.captures_iter(&text) {
                match declared.get(1).or_else(|| declared.get(2)) {
                    Some(written) => found.push(path.parent().unwrap_or(folder.as_path()).join(written.as_str()).with_extension("")),
                    None => found.push(folder.join(&declared[3])),
                }
            }
        }
        TestModules(found)
    }

    pub fn holds(&self, path: &std::path::Path) -> bool {
        self.0.iter().any(|module| path.with_extension("") == *module || path.starts_with(module))
    }
}
