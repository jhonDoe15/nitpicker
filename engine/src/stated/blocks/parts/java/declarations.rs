//! Reads the declarations of a Java file.
use super::{Kind, Reader};
use crate::engine::source::{children, named_children};
use tree_sitter::Node;

impl Reader<'_> {
    /// Reads what declares a name; false for any other node.
    pub fn declaration(&mut self, node: Node) -> bool {
        match node.kind() {
            "class_declaration"
            | "interface_declaration"
            | "enum_declaration"
            | "record_declaration"
            | "annotation_type_declaration" => self.type_declaration(node),
            "type_parameter" => {
                let mut parts = named_children(node).into_iter();
                if let Some(name) = parts.find(|child| child.kind() == "type_identifier") {
                    self.tree.leaf(Kind::Declared, name.byte_range());
                }
            }
            "enum_constant" => self.within(Kind::Other, node, |reader| reader.fields(node, &["arguments", "body"])),
            "variable_declarator" => self.within(Kind::Declarator, node, |reader| {
                reader.named(node, "name", Kind::Binding);
                reader.fields(node, &["value"]);
            }),
            "enhanced_for_statement" => self.within(Kind::Loop, node, |reader| {
                reader.fields(node, &["type"]);
                reader.named(node, "name", Kind::Binding);
                reader.fields(node, &["value", "body"]);
            }),
            "resource" => self.within(Kind::Declaration, node, |reader| {
                reader.fields(node, &["type"]);
                reader.named(node, "name", Kind::Binding);
                if node.child_by_field_name("name").is_some() {
                    reader.fields(node, &["value"]);
                } else {
                    reader.rest(node);
                }
            }),
            "inferred_parameters" => self.within(Kind::Parameters, node, |reader| reader.binding(node)),
            "formal_parameter"
            | "spread_parameter"
            | "catch_formal_parameter"
            | "type_pattern"
            | "record_pattern"
            | "record_pattern_component" => self.within(Kind::Declaration, node, |reader| reader.binding(node)),
            "method_declaration" | "constructor_declaration" | "compact_constructor_declaration" => {
                self.within(Kind::Function, node, |reader| {
                    reader.named(node, "name", Kind::Property);
                    reader.fields(node, &["type_parameters", "parameters", "body"]);
                });
            }
            _ => return false,
        }
        true
    }

    fn type_declaration(&mut self, node: Node) {
        self.within(Kind::Class, node, |reader| {
            reader.named(node, "name", Kind::Declared);
            reader.fields(node, &["type_parameters"]);
            for parameter in node.child_by_field_name("parameters").map_or_default(named_children) {
                reader.node(parameter);
            }
            node.child_by_field_name("body")
                .into_iter()
                .for_each(|body| reader.rest(body));
        });
    }

    fn binding(&mut self, node: Node) {
        for child in children(node) {
            match child.kind() {
                "identifier" => self.tree.leaf(Kind::Binding, child.byte_range()),
                _ if child.is_named() => self.node(child),
                _ => {}
            }
        }
    }
}
