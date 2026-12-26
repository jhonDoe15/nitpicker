//! The brackets of array types, and annotations before them.
use super::super::{Builder, flag};
use crate::engine::source::children;
use tree_sitter::Node;

impl<'t> Builder<'_, 't> {
    pub fn dimensions(&mut self, parent: u32, node: Node<'t>) -> usize {
        let id = self.at(parent, "ArrayDimensions", node);
        let count = self.add_dimensions(id, node);
        self.set_size(id);
        count
    }

    /// Adds the brackets of `node`; returns how many there are.
    pub fn add_dimensions(&mut self, id: u32, node: Node<'t>) -> usize {
        let mut pending: Vec<Node<'t>> = Vec::new();
        let mut current = None;
        for part in children(node) {
            match part.kind() {
                "marker_annotation" | "annotation" => pending.push(part),
                "[" => {
                    let start = pending.first().map_or(part.start_byte(), Node::start_byte);
                    let dim = self.open(id, "ArrayTypeDim", None, start, part.end_byte());
                    self.set(dim, "Varargs", flag(false));
                    for annotation in pending.drain(..) {
                        self.annotation(dim, annotation);
                    }
                    current = Some(dim);
                }
                "]" => {
                    if let Some(dim) = current.take() {
                        self.node(dim).end = part.end_byte();
                    }
                }
                _ => {}
            }
        }
        self.nodes[id as usize].children.len()
    }

    /// Puts type annotations on a type; on an array they belong to the element type.
    pub fn annotate(&mut self, written: u32, annotations: &[Node<'t>]) {
        let Some(first) = annotations.first() else { return };
        let mut target = written;
        while self.node(target).name == "ArrayType" {
            self.node(target).start = first.start_byte();
            let Some(element) = self.node(target).children.first().copied() else {
                break;
            };
            target = element;
        }
        self.node(target).start = first.start_byte();
        let before = self.node(target).children.len();
        for annotation in annotations {
            self.annotation(target, *annotation);
        }
        self.node(target).children.rotate_left(before);
    }
}
