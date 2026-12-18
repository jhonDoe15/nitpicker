//! What the Java unit trees read from tree-sitter nodes, and how they place tree nodes: the same helpers the
//! TypeScript side keeps in `tree/nodes.mts`, with a missing node the grammar promises ending the file's unit pass
//! (the guard hands the file back).
use crate::engine::source::named_children;
use crate::typescript::structure::reuse::trees::{TreeNode, flat, is_space, none};
use regex::Regex;
use std::sync::LazyLock;
use tree_sitter::Node;

const COMMENTS: &[&str] = &["line_comment", "block_comment"];

const STATEMENT_TYPES: &[&str] = &[
    "block",
    "expression_statement",
    "local_variable_declaration",
    "if_statement",
    "return_statement",
    "throw_statement",
    "break_statement",
    "continue_statement",
    "for_statement",
    "enhanced_for_statement",
    "while_statement",
    "do_statement",
    "try_statement",
    "try_with_resources_statement",
    "labeled_statement",
    "synchronized_statement",
    "assert_statement",
    "yield_statement",
    "explicit_constructor_invocation",
    "class_declaration",
    "record_declaration",
    "enum_declaration",
    "interface_declaration",
    "local_class_declaration",
];

/// What a JavaScript regular expression matches with `\s`, as a character class.
const SPACE: &str = r"[\t\n\x0B\x0C\r \u{A0}\u{1680}\u{2000}-\u{200A}\u{2028}\u{2029}\u{202F}\u{205F}\u{3000}\u{FEFF}]";
const WORD: &str = r"[A-Za-z0-9_$]";

static ANNOTATED_ELLIPSIS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(r"^(?:@{WORD}+(?:\.{WORD}+)*{SPACE}*(?:\([^()]*\){SPACE}*)?)+\.{{3}}$")).expect("annotated ellipsis")
});
static ANNOTATED_ELLIPSIS_AND_NAME: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(r"^{SPACE}*(?:@{WORD}+(?:\.{WORD}+)*{SPACE}*(?:\([^()]*\){SPACE}*)?)+\.{{3}}{SPACE}*(?P<name>[\p{{L}}_$][\p{{L}}\p{{N}}_$]*)$"))
        .expect("annotated ellipsis and name")
});

/// A node the grammar guarantees; a file whose tree lacks it is handed back.
pub fn present<T>(value: Option<T>) -> T {
    value.expect("a syntax node the grammar guarantees is missing")
}

pub fn text<'s>(src: &'s str, node: Node) -> &'s str {
    &src[node.byte_range()]
}

/// The text with every white space character removed.
pub fn stripped(text: &str) -> String {
    text.chars().filter(|character| !is_space(*character)).collect()
}

pub fn is_comment(node: Node) -> bool {
    COMMENTS.contains(&node.kind())
}

pub fn code_children<'t>(node: Node<'t>) -> Vec<Node<'t>> {
    named_children(node).into_iter().filter(|child| !is_comment(*child)).collect()
}

pub fn field<'t>(node: Node<'t>, name: &str) -> Option<Node<'t>> {
    node.child_by_field_name(name)
}

pub fn required<'t>(node: Node<'t>, name: &str) -> Node<'t> {
    present(field(node, name))
}

pub fn fields<'t>(node: Node<'t>, name: &str) -> Vec<Node<'t>> {
    let mut cursor = node.walk();
    node.children_by_field_name(name, &mut cursor).collect()
}

pub fn operator_of(node: Node) -> Option<String> {
    field(node, "operator").map(|operator| operator.kind().to_string())
}

pub fn is_statement_node(node: Node) -> bool {
    STATEMENT_TYPES.contains(&node.kind()) || node.parent().is_some_and(|parent| parent.kind() == "block")
}

/// A tree node on the lines of `node`.
pub fn at(kind: &'static str, node: Node, children: Vec<TreeNode>) -> TreeNode {
    TreeNode { kind, children, start: Some(node.start_position().row as u32 + 1), end: Some(node.end_position().row as u32 + 1), ..TreeNode::default() }
}

pub fn valued(kind: &'static str, value: impl Into<String>, node: Node, children: Vec<TreeNode>) -> TreeNode {
    TreeNode { value: Some(value.into()), ..at(kind, node, children) }
}

pub fn maybe_valued(kind: &'static str, value: Option<String>, node: Node, children: Vec<TreeNode>) -> TreeNode {
    TreeNode { value, ..at(kind, node, children) }
}

/// A node the converters leave as it is: its kind and its text on one line.
pub fn opaque(kind: &'static str, src: &str, node: Node) -> TreeNode {
    valued(kind, format!("{}:{}", node.kind(), flat(text(src, node))), node, Vec::new())
}

pub fn type_node(src: &str, node: Option<Node>) -> TreeNode {
    match node {
        Some(node) => valued("type", stripped(text(src, node)), node, Vec::new()),
        None => none(),
    }
}

pub fn literal(kind: &'static str, value: impl Into<String>, node: Node) -> TreeNode {
    TreeNode { literal: Some(kind), ..valued("literal", value, node, Vec::new()) }
}

pub fn number_text(text: &str) -> String {
    text.replace('_', "").to_lowercase()
}

pub fn grouped(value: impl Into<String>, node: Node, children: Vec<TreeNode>) -> TreeNode {
    valued("statement", value, node, children)
}

/// A varargs parameter whose ellipsis has an annotation before it, which the grammar reads as an error.
pub struct Rest<'t> {
    pub kind: Node<'t>,
    pub name: String,
}

fn rest_in_parameter<'t>(src: &str, node: Node<'t>) -> Option<Rest<'t>> {
    let marked = code_children(node).into_iter().any(|child| child.kind() == "ERROR" && ANNOTATED_ELLIPSIS.is_match(text(src, child)));
    marked.then(|| Rest { kind: required(node, "type"), name: text(src, required(node, "name")).to_string() })
}

fn rest_in_error<'t>(src: &str, node: Node<'t>) -> Option<Rest<'t>> {
    let kind = code_children(node).into_iter().find(|child| child.kind() != "modifiers")?;
    if !(kind.kind().ends_with("type") || kind.kind().ends_with("type_identifier")) {
        return None;
    }
    let rest = &text(src, node)[kind.end_byte() - node.start_byte()..];
    let name = ANNOTATED_ELLIPSIS_AND_NAME.captures(rest)?.name("name")?.as_str().to_string();
    Some(Rest { kind, name })
}

pub fn annotated_rest<'t>(src: &str, node: Node<'t>) -> Option<Rest<'t>> {
    if node.parent()?.kind() != "formal_parameters" {
        return None;
    }
    match node.kind() {
        "formal_parameter" => rest_in_parameter(src, node),
        "ERROR" => rest_in_error(src, node),
        _ => None,
    }
}
