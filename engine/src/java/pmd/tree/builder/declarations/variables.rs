//! Local variables, and the declarators of fields and local variables.
use super::super::{Builder, Marks, fields, flag, range, text};
use crate::java::fields::Fields;
use tree_sitter::Node;

impl<'t> Builder<'_, 't> {
    pub fn declarator(&mut self, parent: u32, node: Node<'t>, marks: Marks) {
        let id = self.at(parent, "VariableDeclarator", node);
        let Some(name) = node.field("name") else { return };
        self.set(id, "Name", text(self.text(name)));
        self.set(id, "Initializer", flag(node.field("value").is_some()));
        let dimensions = node.field("dimensions");
        let variable = self.variable(id, name, dimensions, marks);
        if let Some(dimensions) = dimensions {
            self.dimensions(variable, dimensions);
        }
        if let Some(value) = node.field("value") {
            self.expr(id, value);
        }
    }

    pub fn local(&mut self, parent: u32, node: Node<'t>, implicit: &[&'static str]) -> u32 {
        let id = self.at(parent, "LocalVariableDeclaration", node);
        let effective = self.modifiers(id, node, implicit);
        let written = node.field("type").filter(|written| self.text(*written) != "var");
        if let Some(written) = written {
            self.ty(id, written);
        }
        let marks = Marks::local("local", effective.contains(&"final"));
        self.set(id, "TypeInferred", flag(written.is_none()));
        self.set(id, "Visibility", text("local"));
        self.set(id, "Final", flag(marks.is_final));
        let declarators = fields(node, "declarator");
        if let Some(name) = node.field("name").filter(|_| declarators.is_empty()) {
            self.own_declarator(id, node, name, marks);
        }
        for declarator in declarators {
            self.declarator(id, declarator, marks);
        }
        let kids = self.nodes[id as usize]
            .children
            .iter()
            .map(|kid| &self.nodes[*kid as usize]);
        let variable = kids
            .filter(|kid| kid.name == "VariableDeclarator")
            .find_map(|kid| kid.children.first());
        let variable = variable.map(|variable| &self.nodes[*variable as usize]);
        self.node(id).report = variable.map(|variable| (variable.start, variable.end));
        id
    }

    /// The declarator of a resource or a for-each variable, whose name and value are on the declaration itself.
    fn own_declarator(&mut self, declaration: u32, node: Node<'t>, name: Node<'t>, marks: Marks) {
        let is_resource = node.kind() == "resource";
        let value = node.field("value").filter(|_| is_resource);
        let (start, end) = (range(name).0, value.unwrap_or(name).end_byte());
        let id = self.open(declaration, "VariableDeclarator", None, start, end);
        self.set(id, "Name", text(self.text(name)));
        self.set(id, "Initializer", flag(value.is_some()));
        self.variable(id, name, node.field("dimensions"), marks);
        if let Some(value) = value {
            self.expr(id, value);
        }
        if !is_resource {
            self.node(declaration).end = name.end_byte();
        }
    }
}
