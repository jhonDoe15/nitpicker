//! Class types: a name, with the package or the class it stands in.
use super::super::{Builder, is_annotation, text};
use crate::engine::nodes::sitter::code_children;
use tree_sitter::Node;

impl<'t> Builder<'_, 't> {
    /// A class type from a name written with dots: an annotation name, or a qualifier that is a type.
    pub fn named_type(&mut self, parent: u32, node: Node<'t>) -> u32 {
        if matches!(
            node.kind(),
            "scoped_identifier" | "scoped_type_identifier" | "field_access"
        ) {
            return self.scoped_type(parent, node);
        }
        let written = self.text(node);
        match written.rfind('.') {
            // A record pattern's qualified type, which the grammar read as one name (see `grammar::masked`).
            Some(dot) if !written.contains(char::is_whitespace) => {
                self.dotted_type(parent, node, node.start_byte(), dot)
            }
            _ => {
                let id = self.at(parent, "ClassType", node);
                self.set(id, "SimpleName", text(written));
                id
            }
        }
    }

    fn scoped_type(&mut self, parent: u32, node: Node<'t>) -> u32 {
        let id = self.at(parent, "ClassType", node);
        let parts = code_children(node);
        let is_name = |part: &&Node| matches!(part.kind(), "identifier" | "type_identifier");
        let simple = parts.iter().rfind(is_name).copied();
        self.set(
            id,
            "SimpleName",
            text(simple.map_or_default(|simple| self.text(simple))),
        );
        if let Some(scope) = parts.first().copied().filter(|scope| Some(*scope) != simple) {
            let written = self.joined(scope);
            if scope.kind() == "generic_type" || self.names_class(node, &written) {
                self.ty(id, scope);
            } else {
                self.set(id, "PackageQualifier", text(&written));
            }
        }
        for part in parts.into_iter().filter(|part| is_annotation(*part)) {
            self.annotation(id, part);
        }
        id
    }

    /// Whether dotted text names a class here, as opposed to a package.
    fn names_class(&self, at: Node, written: &str) -> bool {
        match self.resolver.class_name(at, written) {
            // A name brought in by a single-type import is a class even when its jar is not on the class path.
            Some(name) => {
                let first = written.split('.').next().unwrap_or(written);
                self.resolver.index.has(&name)
                    || self
                        .resolver
                        .scope
                        .single
                        .get(first)
                        .is_some_and(|imported| name.starts_with(imported.as_str()))
            }
            None => written
                .rsplit('.')
                .next()
                .is_some_and(|last| last.starts_with(char::is_uppercase)),
        }
    }

    /// A class type for `written[..]` of a single name node that holds dots; `dot` is the last one.
    fn dotted_type(&mut self, parent: u32, node: Node<'t>, start: usize, dot: usize) -> u32 {
        let whole = &self.file.text[start..node.end_byte()];
        let id = self.open(parent, "ClassType", Some(node), start, node.end_byte());
        self.set(id, "SimpleName", text(&whole[dot + 1..]));
        self.dotted_scope(id, node, start, dot);
        id
    }

    /// The qualifier `text[start..start + dot]` of a dotted class type: an outer class type, or a package.
    fn dotted_scope(&mut self, id: u32, node: Node<'t>, start: usize, dot: usize) {
        let scope = &self.file.text[start..start + dot];
        if self.names_class(node, scope) {
            let inner = self.open(id, "ClassType", None, start, start + dot);
            let simple = scope.rfind('.');
            self.set(inner, "SimpleName", text(&scope[simple.map_or(0, |at| at + 1)..]));
            if let Some(at) = simple {
                self.dotted_scope(inner, node, start, at);
            }
        } else {
            self.set(id, "PackageQualifier", text(scope));
        }
    }
}
