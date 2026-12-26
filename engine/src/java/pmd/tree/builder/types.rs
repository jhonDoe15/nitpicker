//! Types as they are written: classes, arrays, primitives and type parameters.
mod dimensions;
mod named;

use super::{Builder, count, find, flag, is_annotation, text};
use crate::engine::nodes::sitter::code_children;
use crate::java::fields::Fields;
use tree_sitter::Node;

impl<'t> Builder<'_, 't> {
    pub fn ty(&mut self, parent: u32, node: Node<'t>) -> u32 {
        match node.kind() {
            "generic_type" => self.generic_type(parent, node),
            "array_type" => self.array_type(parent, node),
            "integral_type" | "floating_point_type" | "boolean_type" => {
                let id = self.at(parent, "PrimitiveType", node);
                self.set(id, "Kind", text(self.text(node)));
                id
            }
            "void_type" => self.at(parent, "VoidType", node),
            "annotated_type" => {
                let parts = code_children(node);
                let Some((inner, annotations)) = parts.split_last() else {
                    return self.at(parent, "ClassType", node);
                };
                let id = self.ty(parent, *inner);
                self.annotate(id, annotations);
                id
            }
            "wildcard" => self.wildcard(parent, node),
            _ => self.named_type(parent, node),
        }
    }

    fn generic_type(&mut self, parent: u32, node: Node<'t>) -> u32 {
        let parts = code_children(node);
        let Some(base) = parts.first() else {
            return self.at(parent, "ClassType", node);
        };
        let id = self.ty(parent, *base);
        self.node(id).end = node.end_byte();
        self.node(id).source = Some(node);
        self.type_arguments(id, find(node, "type_arguments"));
        id
    }

    fn array_type(&mut self, parent: u32, node: Node<'t>) -> u32 {
        let id = self.at(parent, "ArrayType", node);
        if let Some(element) = node.field("element") {
            self.ty(id, element);
        }
        let dimensions = node.field("dimensions");
        let depth = dimensions.map_or(0, |dimensions| self.dimensions(id, dimensions));
        self.set(id, "ArrayDepth", count(depth));
        id
    }

    fn wildcard(&mut self, parent: u32, node: Node<'t>) -> u32 {
        let id = self.at(parent, "WildcardType", node);
        self.set(id, "LowerBound", flag(find(node, "super").is_some()));
        for kid in code_children(node) {
            if is_annotation(kid) {
                self.annotation(id, kid);
            } else if kid.kind() != "super" {
                self.ty(id, kid);
            }
        }
        id
    }

    /// The type arguments between `<` and `>`, when there are any.
    pub fn type_arguments(&mut self, parent: u32, written: Option<Node<'t>>) {
        let Some(node) = written else { return };
        let id = self.at(parent, "TypeArguments", node);
        for kid in code_children(node) {
            self.ty(id, kid);
        }
        self.set_size(id);
        self.set(id, "Diamond", flag(self.nodes[id as usize].children.is_empty()));
    }

    /// The type parameters a declaration has, when it has any.
    pub fn type_parameters(&mut self, parent: u32, declaration: Node<'t>) {
        let Some(node) = declaration.field("type_parameters") else {
            return;
        };
        let id = self.at(parent, "TypeParameters", node);
        for kid in code_children(node) {
            if kid.kind() == "type_parameter" {
                self.type_parameter(id, kid);
            }
        }
        self.set_size(id);
    }

    fn type_parameter(&mut self, parent: u32, node: Node<'t>) {
        let id = self.at(parent, "TypeParameter", node);
        for part in code_children(node) {
            match part.kind() {
                "marker_annotation" | "annotation" => self.annotation(id, part),
                "type_identifier" | "identifier" => self.set_name(id, self.text(part)),
                "type_bound" => {
                    if let Some(both) = self.types_together(id, "IntersectionType", &code_children(part)) {
                        self.node(both).source = Some(part);
                    }
                }
                _ => {}
            }
        }
    }

    /// One type as it is, or several under one node of this name, which is returned.
    pub fn types_together(&mut self, parent: u32, name: &'static str, types: &[Node<'t>]) -> Option<u32> {
        let together = if types.len() > 1 {
            self.around(parent, name, types)
        } else {
            None
        };
        for written in types {
            self.ty(together.unwrap_or(parent), *written);
        }
        together
    }
}
