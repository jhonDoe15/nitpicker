//! New objects and arrays.
use super::super::{Builder, count, find, flag, is_annotation, is_code, text};
use crate::engine::nodes::sitter::code_children;
use crate::engine::source::children;
use crate::java::fields::Fields;
use tree_sitter::Node;

impl<'t> Builder<'_, 't> {
    pub fn constructor_call(&mut self, parent: u32, node: Node<'t>) -> u32 {
        let id = self.at(parent, "ConstructorCall", node);
        let mut before_new = children(node).into_iter().take_while(|part| part.kind() != "new");
        if let Some(outer) = before_new.find(|part| is_code(*part)) {
            self.expr(id, outer);
        }
        self.type_arguments(id, node.field("type_arguments"));
        if let Some(written) = node.field("type") {
            self.ty(id, written);
        }
        if let Some(arguments) = node.field("arguments") {
            self.arguments(id, arguments);
        }
        let body = find(node, "class_body");
        if let Some(body) = body {
            self.anonymous(id, body, false);
        }
        self.set(id, "MethodName", text("new"));
        self.set(id, "AnonymousClass", flag(body.is_some()));
        id
    }

    pub fn array_creation(&mut self, parent: u32, node: Node<'t>) -> u32 {
        let id = self.at(parent, "ArrayAllocation", node);
        let element = node.field("type");
        let depth = element.map_or(0, |element| self.allocated_type(id, node, element));
        if let Some(value) = node.field("value") {
            self.expr(id, value);
        }
        self.set(id, "ArrayDepth", count(depth));
        id
    }

    /// The array type after `new`; returns how many dimensions it has.
    fn allocated_type(&mut self, parent: u32, node: Node<'t>, element: Node<'t>) -> usize {
        let mut sizes = code_children(node);
        sizes.retain(|kid| matches!(kid.kind(), "dimensions_expr" | "dimensions"));
        let end = sizes.last().unwrap_or(&element).end_byte();
        let id = self.open(parent, "ArrayType", None, element.start_byte(), end);
        let written = self.ty(id, element);
        let mut annotations = code_children(node);
        annotations.retain(|part| is_annotation(*part));
        if let Some(first) = annotations.first() {
            self.node(id).start = first.start_byte();
        }
        self.annotate(written, &annotations);
        let mut depth = 0;
        if let Some(list) = self.around(id, "ArrayDimensions", &sizes) {
            for size in sizes {
                self.allocated_dimensions(list, size);
            }
            self.set_size(list);
            depth = self.node(list).children.len();
        }
        self.set(id, "ArrayDepth", count(depth));
        depth
    }

    /// A dimension with a length, or the empty ones after it.
    fn allocated_dimensions(&mut self, parent: u32, node: Node<'t>) {
        if node.kind() == "dimensions_expr" {
            let id = self.at(parent, "ArrayDimExpr", node);
            self.set(id, "Varargs", flag(false));
            if let Some(length) = code_children(node).last() {
                self.expr(id, *length);
            }
            return;
        }
        let written = self.text(node);
        for (offset, _) in written.match_indices('[') {
            let close = written[offset..].find(']');
            let end = close.map_or(written.len(), |close| offset + close + 1);
            let start = node.start_byte();
            let id = self.open(parent, "ArrayTypeDim", None, start + offset, start + end);
            self.set(id, "Varargs", flag(false));
        }
    }
}
