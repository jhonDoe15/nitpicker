//! The tree-sitter rules: `no-unknown-tree-sitter-field` (a field name the grammar does not define) and
//! `require-tree-sitter-error-check` (a walk over children without a check for parser error nodes). Here: which
//! module a statement loads and which grammar packages a module source or a `.wasm` name points to.
mod converted;
mod error_check;
pub(crate) mod grammar;
pub(crate) mod json;
mod narrowing;
pub(crate) mod unknown_field;

use crate::typescript::rules::support::view::{Node, Value};
use regex::Regex;
use std::sync::LazyLock;

pub use error_check::check as require_tree_sitter_error_check;
pub use unknown_field::check as no_unknown_tree_sitter_field;

const BINDINGS: [&str; 2] = ["web-tree-sitter", "tree-sitter"];

static GRAMMAR_PACKAGE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^((?:@[0-9A-Za-z_.-]+/)?tree-sitter-[0-9A-Za-z_-]+)(?:/[^\n\r\x{2028}\x{2029}]*)?$").expect("pattern"));
static WASM_NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"tree-sitter-([0-9A-Za-z_-]+)\.wasm").expect("pattern"));

fn literal_source(node: Option<Node>) -> Option<String> {
    let node = node.filter(|node| node.is("Literal") && matches!(node.get("value"), Value::Text(..)))?;
    node.text("value").map(|value| value.into_owned())
}

/// `sourceOf`: the module an import, a dynamic import or a `require(...)` call names.
pub fn source_of(node: Node) -> Option<String> {
    if node.is("ImportDeclaration") || node.is("ImportExpression") {
        return literal_source(node.node("source"));
    }
    let required = node.is("CallExpression") && node.node("callee").is_some_and(|callee| callee.is("Identifier") && callee.name().as_deref() == Some("require"));
    if required { literal_source(node.list("arguments").first().copied().flatten()) } else { None }
}

/// `stringText`: the value of a string literal or the cooked text of a template part.
pub fn string_text(node: Node) -> Option<String> {
    if node.is("Literal") {
        return literal_source(Some(node));
    }
    match node.get("value") {
        Value::Node(index) => node.view.at(index).text("cooked").map(|cooked| cooked.into_owned()),
        _ => None,
    }
}

pub fn is_tree_sitter_binding(source: &str) -> bool {
    BINDINGS.contains(&source)
}

pub fn grammar_packages_in_source(text: &str) -> Vec<String> {
    GRAMMAR_PACKAGE.captures(text).and_then(|found| found.get(1)).map(|found| vec![found.as_str().to_string()]).unwrap_or_default()
}

pub fn grammar_packages_in_wasm(text: &str) -> Vec<String> {
    let Some(wasm) = WASM_NAME.captures(text).and_then(|found| found.get(1)) else { return Vec::new() };
    let wasm = wasm.as_str();
    let mut names = vec![format!("tree-sitter-{wasm}")];
    let dashed = format!("tree-sitter-{}", wasm.replace('_', "-"));
    if dashed != names[0] {
        names.push(dashed);
    }
    names
}
