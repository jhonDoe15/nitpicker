//! Converts the syntax nodes under one unit into tree nodes, one converter per node kind. A node is converted when
//! its parent asks for it (the TypeScript side converts the whole unit bottom-up and looks nodes up; the result is
//! the same). A node without a converter stays an opaque statement or expression.
use super::names::Names;
use super::nodes::{at, code_children, is_comment, is_statement_node, opaque, text, type_node};
use crate::typescript::structure::reuse::trees::{SNIPPET_KINDS, SNIPPET_LENGTH, TreeNode, flat};
use tree_sitter::Node;

const ELLIPSIS: &str = "...";

/// What converting one node gives: a tree node, or the several statements one declaration stands for.
pub enum Converted {
    One(TreeNode),
    Many(Vec<TreeNode>),
}

pub struct Context<'a> {
    pub src: &'a str,
    pub names: Names<'a>,
}

/// The text with white space runs folded, cut to `limit` UTF-16 code units with an ellipsis.
fn short_text(source: &str, limit: usize) -> String {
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

impl<'a> Context<'a> {
    pub fn text(&self, node: Node) -> &'a str {
        text(self.src, node)
    }

    pub fn type_node(&self, node: Option<Node>) -> TreeNode {
        type_node(self.src, node)
    }

    pub fn opaque(&self, kind: &'static str, node: Node) -> TreeNode {
        opaque(kind, self.src, node)
    }

    /// A name read in the unit, placed where `node` is.
    pub fn name(&self, name: &str, node: Node) -> TreeNode {
        TreeNode { start: Some(node.start_position().row as u32 + 1), end: Some(node.end_position().row as u32 + 1), ..self.names.name_node(name) }
    }

    /// A method called without a receiver, placed where `node` is.
    pub fn method(&self, name: &str, node: Node) -> TreeNode {
        TreeNode { start: Some(node.start_position().row as u32 + 1), end: Some(node.end_position().row as u32 + 1), ..self.names.method_node(name) }
    }

    fn snippet(&self, converted: Converted, node: Node) -> Converted {
        match converted {
            Converted::One(mut tree) if tree.text.is_none() && SNIPPET_KINDS.contains(&tree.kind) => {
                tree.text = Some(short_text(self.text(node), SNIPPET_LENGTH));
                Converted::One(tree)
            }
            other => other,
        }
    }

    fn convert(&self, node: Node) -> Option<Converted> {
        if !node.is_named() || is_comment(node) {
            return None;
        }
        self.statement(node).or_else(|| self.expression(node).map(Converted::One))
    }

    /// The conversion of `node`: its converter's result, or the opaque node for a kind no converter reads.
    pub fn raw(&self, node: Node) -> Converted {
        match self.convert(node) {
            Some(converted) => self.snippet(converted, node),
            None => Converted::One(self.opaque(if is_statement_node(node) { "statement" } else { "expression" }, node)),
        }
    }

    /// The conversion of `node` as one tree node: several statements become a block.
    pub fn get(&self, node: Node) -> TreeNode {
        match self.raw(node) {
            Converted::One(tree) => tree,
            Converted::Many(list) => at("block", node, list),
        }
    }

    /// The statements `node` stands for.
    pub fn statements(&self, node: Node) -> Vec<TreeNode> {
        match self.raw(node) {
            Converted::One(tree) => vec![tree],
            Converted::Many(list) => list,
        }
    }

    pub fn list(&self, nodes: &[Node]) -> Vec<TreeNode> {
        nodes.iter().flat_map(|node| self.statements(*node)).collect()
    }

    pub fn each(&self, node: Node) -> Vec<TreeNode> {
        code_children(node).into_iter().map(|child| self.get(child)).collect()
    }

    /// `node` as a block: a block converts as itself, any other statement becomes a block of its own statements.
    pub fn block_of(&self, node: Option<Node>) -> TreeNode {
        match node {
            None => crate::typescript::structure::reuse::trees::none(),
            Some(node) if node.kind() == "block" => self.get(node),
            Some(node) => at("block", node, self.statements(node)),
        }
    }
}
