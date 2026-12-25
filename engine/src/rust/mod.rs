//! Rust on the engine: tree-sitter-rust, the structure facts of each `fn`, token duplicates, near-duplicate units
//! and custom rules with `language: rust`. Types stay with clippy.
pub mod bindings;
pub mod calls;
pub mod cli;
pub mod context;
pub mod crates;
pub mod design;
mod grammar;
pub mod repeats;
pub mod rules;
mod standing;
pub mod starts;
pub mod structure;
pub mod test_modules;
pub mod tree;
pub mod typed;
pub mod units;
mod unstable;
#[cfg(test)]
mod tests;

use crate::engine::source::{SourceFile, Token};
use crate::engine::{FileFacts, FileRule, FunctionMetric, Language};
use std::hash::{Hash, Hasher};
use tree_sitter::Node;

pub struct Rust;

/// Runs the custom Rust rules of the run on each file.
struct CustomRules;

impl FileRule for CustomRules {
    fn id(&self) -> &'static str {
        "_CustomRust"
    }
    fn check(&self, file: &SourceFile, out: &mut Vec<crate::engine::finding::Finding>) {
        crate::custom::rust::run(file, out);
    }
    fn selected(&self, _only: Option<&[String]>) -> bool {
        crate::custom::rust::active()
    }
}

#[derive(Default)]
pub struct Settings {
    pub tests: std::sync::Arc<test_modules::TestModules>,
}

struct OutsideTests {
    rule: Box<dyn FileRule>,
    tests: std::sync::Arc<test_modules::TestModules>,
}

impl OutsideTests {
    fn applies(&self, file: &SourceFile) -> bool {
        self.rule.id().ends_with("-in-tests") || !self.tests.holds(std::path::Path::new(&file.path))
    }
}

impl FileRule for OutsideTests {
    fn id(&self) -> &'static str {
        self.rule.id()
    }
    fn check(&self, file: &SourceFile, out: &mut Vec<crate::engine::finding::Finding>) {
        if self.applies(file) {
            self.rule.check(file, out);
        }
    }
    fn needs_project(&self) -> bool {
        self.rule.needs_project()
    }
    fn check_in(&self, file: &SourceFile, project: &crate::engine::Project, out: &mut Vec<crate::engine::finding::Finding>) {
        if self.applies(file) {
            self.rule.check_in(file, project, out);
        }
    }
    fn selected(&self, only: Option<&[String]>) -> bool {
        self.rule.selected(only)
    }
    fn finish(&self, project: &crate::engine::Project, out: &mut Vec<crate::engine::finding::Finding>) {
        self.rule.finish(project, out);
    }
}

impl Language for Rust {
    fn id(&self) -> &'static str {
        "rust"
    }
    fn extensions(&self) -> &'static [&'static str] {
        &["rs"]
    }
    fn grammar(&self) -> tree_sitter::Language {
        tree_sitter_rust::LANGUAGE.into()
    }
    fn second_text(&self, text: &str) -> Option<String> {
        grammar::masked(text)
    }
    fn rules(&self, options: &crate::engine::Options) -> Vec<Box<dyn FileRule>> {
        let tests = options.language::<Settings>().map(|settings| settings.tests.clone()).unwrap_or_default();
        let mut rules: Vec<Box<dyn FileRule>> = vec![Box::new(CustomRules)];
        rules.extend(rules::all().into_iter().map(|rule| Box::new(OutsideTests { rule, tests: tests.clone() }) as Box<dyn FileRule>));
        rules
    }
    fn facts(&self, file: &SourceFile) -> FileFacts {
        let functions = structure::functions(file).into_iter().map(|function| metric(file, function)).collect();
        FileFacts { tokens: tokens(file), functions }
    }
}

fn metric(file: &SourceFile, function: structure::Function) -> FunctionMetric {
    FunctionMetric {
        file: file.path.clone(),
        name: function.function,
        line: function.start as usize,
        lines: function.lines as usize,
        cyclomatic: function.cyclomatic,
        parameters: function.parameters,
        max_nesting: function.max_control_nesting,
    }
}

/// Items left out of the token stream: they repeat by design (imports, attributes) or are not code (comments).
const UNTOKENED: &[&str] = &["use_declaration", "attribute_item", "inner_attribute_item", "line_comment", "block_comment", "extern_crate_declaration"];

fn token_kind(file: &SourceFile, node: Node) -> u32 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    node.kind_id().hash(&mut hasher);
    if node.is_named() {
        file.text_of(node).hash(&mut hasher);
    }
    hasher.finish() as u32
}

/// The leaves of the file in order, for the token-window duplicate pass.
pub fn tokens(file: &SourceFile) -> Vec<Token> {
    let mut found = Vec::new();
    let mut cursor = file.tree.root_node().walk();
    loop {
        let node = cursor.node();
        let skipped = UNTOKENED.contains(&node.kind());
        if !skipped && node.child_count() == 0 {
            found.push(Token { kind: token_kind(file, node), line: node.start_position().row as u32 + 1 });
        }
        if !skipped && cursor.goto_first_child() {
            continue;
        }
        loop {
            if cursor.goto_next_sibling() {
                break;
            }
            if !cursor.goto_parent() {
                return found;
            }
        }
    }
}

/// The text of the attributes written right before an item, nearest first, comments between them skipped. The
/// siblings are read in one pass: asking each node for the one before it walks them again every time.
pub fn attributes<'f>(file: &'f SourceFile, item: Node) -> Vec<&'f str> {
    let mut found = Vec::new();
    let Some(holder) = crate::engine::source::parent(item) else { return found };
    let mut cursor = holder.walk();
    for node in holder.children(&mut cursor).take_while(|node| node.id() != item.id()) {
        match node.kind() {
            "attribute_item" => found.push(file.text_of(node)),
            "line_comment" | "block_comment" => {}
            _ => found.clear(),
        }
    }
    found.reverse();
    found
}

/// Whether the attributes mark the item as test code: `#[test]` and test macros like `#[tokio::test]`, or
/// `#[cfg(test)]` (`#![cfg(test)]` inside) and conditions that need `test` (`cfg(all(test, not(windows)))`), but
/// not `cfg(not(test))` or `cfg(any(test, ..))`.
pub fn is_test(attributes: &[&str]) -> bool {
    attributes.iter().any(|attribute| {
        let flat: String = attribute.chars().filter(|letter| !letter.is_whitespace()).collect();
        let inner = flat.trim_start_matches('#').trim_start_matches('!').trim_start_matches('[').trim_end_matches(']');
        let path = inner.split('(').next().unwrap_or_default();
        path == "test" || path.ends_with("::test") || (path == "cfg" && needs_test(inner))
    })
}

/// Whether a `cfg(..)` condition holds only when `test` is set: `test` itself, an `all` with such a part, or an
/// `any` whose every part is one.
fn needs_test(condition: &str) -> bool {
    static QUOTED: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| regex::Regex::new(r#""[^"]*""#).expect("regex"));
    let condition = QUOTED.replace_all(condition, "\"\"");
    let inside = condition.strip_prefix("cfg(").and_then(|rest| rest.strip_suffix(')')).unwrap_or_default();
    parts(inside).iter().any(|part| requires(part))
}

/// The comma-separated parts of a condition list, nested parentheses kept whole.
fn parts(list: &str) -> Vec<&str> {
    let (mut found, mut depth, mut start) = (Vec::new(), 0usize, 0);
    for (at, letter) in list.char_indices() {
        match letter {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                found.push(&list[start..at]);
                start = at + 1;
            }
            _ => {}
        }
    }
    found.push(&list[start..]);
    found.into_iter().filter(|part| !part.is_empty()).collect()
}

fn requires(part: &str) -> bool {
    let (name, inner) = match part.split_once('(') {
        Some((name, rest)) => (name, rest.strip_suffix(')').unwrap_or(rest)),
        None => (part, ""),
    };
    match name {
        "test" => inner.is_empty(),
        "all" => parts(inner).iter().any(|part| requires(part)),
        "any" => !parts(inner).is_empty() && parts(inner).iter().all(|part| requires(part)),
        _ => false,
    }
}
