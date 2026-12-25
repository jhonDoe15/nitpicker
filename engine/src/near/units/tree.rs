//! The language-neutral tree of a unit's body: every language builds the same node kinds (`function`, `block`, `if`,
//! `call`, `name`...), so one search compares them. White space is what a JavaScript `\s` matches, since the Node
//! analyzers build the same trees.
use serde::Serialize;

#[derive(Serialize, Clone, Debug, Default)]
pub struct TreeNode {
    pub kind: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub literal: Option<&'static str>,
    pub children: Vec<TreeNode>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub binding: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub item: Option<String>,
    /// Set by the Java trees on a name or member that a `volatile` field can change between reads.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unstable: Option<bool>,
}

pub const SNIPPET_LENGTH: usize = 60;
pub const SNIPPET_KINDS: &[&str] = &[
    "call",
    "new",
    "member",
    "index",
    "binary",
    "unary",
    "update",
    "assign",
    "conditional",
    "lambda",
    "expression",
];
const ELLIPSIS: &str = "...";

/// A tree node on the lines of the syntax node `node`.
pub fn at(kind: &'static str, node: tree_sitter::Node, children: Vec<TreeNode>) -> TreeNode {
    let (start, end) = (node.start_position().row as u32 + 1, node.end_position().row as u32 + 1);
    TreeNode {
        kind,
        children,
        start: Some(start),
        end: Some(end),
        ..TreeNode::default()
    }
}

pub fn valued(
    kind: &'static str,
    value: impl Into<String>,
    node: tree_sitter::Node,
    children: Vec<TreeNode>,
) -> TreeNode {
    TreeNode {
        value: Some(value.into()),
        ..at(kind, node, children)
    }
}

pub fn none() -> TreeNode {
    TreeNode {
        kind: "none",
        ..TreeNode::default()
    }
}

/// What a JavaScript regular expression matches with `\s`.
pub fn is_space(character: char) -> bool {
    matches!(
        character,
        '\t' | '\n' | '\u{b}' | '\u{c}' | '\r' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}' | '\u{feff}'
    )
}

/// The text with every run of white space folded to one space.
pub fn flat(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut spaced = false;
    for character in text.chars() {
        if is_space(character) {
            if !spaced {
                out.push(' ');
            }
            spaced = true;
        } else {
            out.push(character);
            spaced = false;
        }
    }
    out
}

/// The text with white space runs folded, cut to `limit` UTF-16 code units with an ellipsis.
pub fn short_text(source: &str, limit: usize) -> String {
    let folded = flat(source);
    if folded.encode_utf16().count() <= limit {
        return folded;
    }
    let mut out = String::new();
    let mut units = 0;
    for character in folded.chars() {
        units += character.len_utf16();
        if units > limit - ELLIPSIS.len() {
            break;
        }
        out.push(character);
    }
    out.push_str(ELLIPSIS);
    out
}
