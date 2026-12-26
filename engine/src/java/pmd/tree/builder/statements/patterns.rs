//! Patterns of `instanceof` and of switch labels.
use super::super::{Builder, Marks, text};
use crate::engine::nodes::sitter::code_children;
use tree_sitter::Node;

impl<'t> Builder<'_, 't> {
    pub fn pattern(&mut self, parent: u32, node: Node<'t>) {
        match node.kind() {
            "pattern" => {
                if let Some(inner) = code_children(node).first() {
                    self.pattern(parent, *inner);
                }
            }
            "record_pattern" => {
                let id = self.at(parent, "RecordPattern", node);
                for kid in code_children(node) {
                    if kid.kind() == "record_pattern_body" {
                        self.record_pattern_body(id, kid);
                    } else {
                        self.ty(id, kid);
                    }
                }
            }
            _ => {
                let parts = code_children(node);
                let name = parts.iter().rfind(|part| part.kind() == "identifier").copied();
                let is_type = |part: &&Node| part.kind() != "modifiers" && Some(**part) != name;
                self.type_pattern(parent, node, (parts.iter().find(is_type).copied(), name));
            }
        }
    }

    fn record_pattern_body(&mut self, parent: u32, node: Node<'t>) {
        let id = self.at(parent, "PatternList", node);
        for part in code_children(node) {
            let inner = if part.kind() == "record_pattern_component" {
                code_children(part)
            } else {
                vec![part]
            };
            if let [written, name] = inner[..] {
                let written = Some(written).filter(|written| self.text(*written) != "var");
                self.type_pattern(id, part, (written, Some(name)));
            } else if let Some(only) = inner.first() {
                self.pattern(id, *only);
            }
        }
        self.set_size(id);
    }

    /// A type and the name of the variable it declares, each when it is written.
    fn type_pattern(&mut self, parent: u32, node: Node<'t>, (written, name): (Option<Node<'t>>, Option<Node<'t>>)) {
        let id = self.at(parent, "TypePattern", node);
        self.modifiers(id, node, &[]);
        self.set(id, "Visibility", text("package"));
        if let Some(written) = written {
            self.ty(id, written);
        }
        if let Some(name) = name {
            self.variable(id, name, None, Marks::local("local", false));
        }
    }
}
