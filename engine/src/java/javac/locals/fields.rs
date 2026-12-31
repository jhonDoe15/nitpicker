//! The fields and constants of a file, by body and by name.
use super::Scopes;
use crate::engine::source::{SourceFile, parent};
use crate::java::helpers::declarators;
use tree_sitter::Node;

impl<'t> Scopes<'t> {
    pub(super) fn list_fields(&mut self, file: &SourceFile, declaration: Node<'t>) {
        self.field_declarations.push(declaration);
        let body = parent(declaration);
        for declarator in declarators(declaration) {
            let Some(name) = declarator.child_by_field_name("name") else {
                continue;
            };
            let name = file.text_of(name).to_string();
            if let Some(body) = body {
                let fields = self.fields.entry(body.id()).or_default();
                fields.entry(name.clone()).or_insert(declarator);
            }
            self.named_fields
                .entry(name)
                .or_default()
                .push((declaration, declarator));
        }
    }

    pub fn fields_named(&self, name: &str) -> &[(Node<'t>, Node<'t>)] {
        self.named_fields.get(name).map_or(&[], Vec::as_slice)
    }

    pub fn field(&self, body: Node, name: &str) -> Option<Node<'t>> {
        self.fields.get(&body.id())?.get(name).copied()
    }
}
