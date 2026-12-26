//! An expression as javac prints its tree (`JCTree.toString`), which Error Prone puts into messages: comments and line
//! breaks dropped, one space around binary operators, none after a cast or around `->`, literals by their value, and
//! the adjacent string literals of a `+` chain folded the way javac's parser folds them. Written from javac's output on
//! Error Prone's own sources and on probes (`parity/errorprone/PrettyDump.java`). Block bodies are exact on their
//! first line only, which is what messages are compared by.
use crate::engine::source::{SourceFile, children};
use std::collections::HashMap;
use tree_sitter::Node;

mod binary;
mod expressions;
mod lambdas;
mod literals;
mod types;

pub use literals::quoted;

pub fn printed(file: &SourceFile, node: Node) -> String {
    let mut out = String::new();
    Printer { file, google: None }.expression(node, &mut out);
    out
}

/// The expression as Error Prone's InlineMe `GooglePrinter` prints a copy of it: a space after a cast, lambdas as
/// `a -> b` and `(A a, B b) -> c`, and each identifier in `qualified` (by node id) after its qualifier and a dot.
pub fn printed_google(file: &SourceFile, node: Node, qualified: &HashMap<usize, String>) -> String {
    let mut out = String::new();
    Printer {
        file,
        google: Some(qualified),
    }
    .expression(node, &mut out);
    out
}

/// An annotation as javac prints it: `@` and the name as written, then `(` and its arguments when it has any.
pub fn annotation_printed(file: &SourceFile, node: Node) -> String {
    let mut out = String::new();
    Printer { file, google: None }.annotation(node, &mut out);
    out
}

struct Printer<'a> {
    file: &'a SourceFile,
    google: Option<&'a HashMap<usize, String>>,
}

fn parts(node: Node) -> Vec<Node> {
    children(node)
        .into_iter()
        .filter(|part| !part.kind().ends_with("comment"))
        .collect()
}

fn operator(node: Node<'_>) -> Option<Node<'_>> {
    node.child_by_field_name("operator")
}

fn is_annotation(node: Node) -> bool {
    matches!(node.kind(), "marker_annotation" | "annotation")
}

impl Printer<'_> {
    fn text(&self, node: Node) -> &str {
        self.file.text_of(node)
    }

    fn joined(&self, nodes: &[Node], separator: &str, out: &mut String) {
        for (at, node) in nodes.iter().enumerate() {
            if at > 0 {
                out.push_str(separator);
            }
            self.expression(*node, out);
        }
    }

    fn block(&self, node: Node, out: &mut String) {
        out.push_str("{\n");
        let inner = self
            .text(node)
            .trim()
            .trim_start_matches('{')
            .trim_end_matches('}')
            .trim();
        for line in inner.lines().filter(|line| !line.trim().is_empty()) {
            out.push_str("    ");
            out.push_str(line.trim());
            out.push('\n');
        }
        out.push('}');
    }

    /// As many `[]` as the node writes.
    fn dimensions(&self, node: Node, out: &mut String) {
        out.push_str(&"[]".repeat(self.text(node).matches('[').count()));
    }

    /// The source text with each run of whitespace as one space, for forms javac prints as written.
    fn collapsed(&self, node: Node) -> String {
        self.text(node).split_whitespace().collect::<Vec<_>>().join(" ")
    }
}

#[cfg(test)]
#[path = "javac_print_test.rs"]
mod tests;
