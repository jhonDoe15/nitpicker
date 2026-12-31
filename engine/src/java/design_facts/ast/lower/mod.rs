//! The tree-sitter tree lowered into javac's shape.
mod class;
mod decl;
mod expr;
mod stmt;
mod types;

use super::{Ast, Flavor, Id, J, Kind};
use crate::engine::source::named_children;
use tree_sitter::Node;

pub(super) fn is_comment(node: Node) -> bool {
    matches!(node.kind(), "line_comment" | "block_comment")
}

/// The named children of a node but its comments.
pub(super) fn parts(node: Node<'_>) -> Vec<Node<'_>> {
    named_children(node)
        .into_iter()
        .filter(|child| !is_comment(*child))
        .collect()
}

pub(super) fn is_annotation(node: Node) -> bool {
    matches!(node.kind(), "annotation" | "marker_annotation")
}

pub(super) fn flavor(node_kind: &str) -> Option<Flavor> {
    match node_kind {
        "class_declaration" => Some(Flavor::Class),
        "interface_declaration" => Some(Flavor::Interface),
        "enum_declaration" => Some(Flavor::Enum),
        "record_declaration" => Some(Flavor::Record),
        "annotation_type_declaration" => Some(Flavor::Annotation),
        _ => None,
    }
}

/// The top-level types of a file.
pub(in crate::java::design_facts) fn lower_unit<'t>(ast: &mut Ast<'t>, unit: usize) -> Vec<Id> {
    let sources = ast.sources;
    let mut lower = Lower { ast, unit };
    let types = parts(sources[unit].tree.root_node())
        .into_iter()
        .filter(|node| flavor(node.kind()).is_some());
    types.map(|node| lower.class(node)).collect()
}

pub(super) struct Lower<'a, 't> {
    pub ast: &'a mut Ast<'t>,
    pub unit: usize,
}

impl<'t> Lower<'_, 't> {
    pub(super) fn push(&mut self, node: Node<'t>, kind: Kind) -> Id {
        let id = self.ast.nodes.len() as Id;
        self.ast.nodes.push(J {
            kind,
            unit: self.unit,
            node,
            start: node.start_byte(),
            end: node.end_byte(),
            line: node.start_position().row + 1,
        });
        id
    }

    pub(super) fn text(&self, node: Node) -> String {
        self.ast.sources[self.unit].text_of(node).to_string()
    }

    pub(super) fn field(&self, node: Node<'t>, name: &str) -> String {
        node.child_by_field_name(name).map_or_default(|child| self.text(child))
    }
}
