//! The members of a type.
use super::super::modifiers::visibility;
use super::super::{Builder, Marks, fields, find, flag, range, text};
use super::{Owner, Place, TYPE_DECLARATIONS};
use crate::java::fields::Fields;
use tree_sitter::Node;

impl<'t> Builder<'_, 't> {
    pub fn member(&mut self, parent: u32, node: Node<'t>, owner: Owner) {
        match node.kind() {
            "field_declaration" | "constant_declaration" | "local_variable_declaration" => {
                self.field_declaration(parent, node, owner);
            }
            "method_declaration" | "annotation_type_element_declaration" => self.method(parent, node, owner),
            "constructor_declaration" => self.constructor(parent, node, owner),
            "compact_constructor_declaration" => self.compact_constructor(parent, node, owner),
            "static_initializer" | "block" => {
                let id = self.at(parent, "Initializer", node);
                let is_static = node.kind() == "static_initializer";
                self.set(id, "Static", flag(is_static));
                if let Some(body) = if is_static { find(node, "block") } else { Some(node) } {
                    self.block(id, body);
                }
            }
            kind if TYPE_DECLARATIONS.contains(&kind) => self.type_declaration(parent, node, Place::Inside(owner)),
            _ => {}
        }
    }

    fn field_declaration(&mut self, parent: u32, node: Node<'t>, owner: Owner) {
        let id = self.at(parent, "FieldDeclaration", node);
        let implicit: &[&'static str] = if owner.is_interface() {
            &["public", "static", "final"]
        } else {
            &[]
        };
        let effective = self.modifiers(id, node, implicit);
        if let Some(written) = node.field("type") {
            self.ty(id, written);
        }
        let marks = Marks {
            visibility: visibility(&effective),
            is_field: true,
            is_static: effective.contains(&"static"),
            is_final: effective.contains(&"final"),
        };
        let declarators = fields(node, "declarator");
        let first = declarators.first().and_then(|first| first.field("name"));
        self.node(id).report = first.map(range);
        for declarator in declarators {
            self.declarator(id, declarator, marks);
        }
        self.set(id, "Static", flag(marks.is_static));
        self.set(id, "Visibility", text(marks.visibility));
    }
}
