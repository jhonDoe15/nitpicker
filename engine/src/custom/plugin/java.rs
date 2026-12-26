//! The PMD-shaped tree of a Java file as a plugin sees it: PMD 7 node kinds and attributes, no fields, and the type
//! answers the `type`, `subtypeOf` and `annotated` matchers use.
use super::host::{Answer, Tree};
use crate::java::pmd::tree::{ROOT, Value};
use crate::java::pmd::xpath::eval::{Focus, Machine};
use crate::java::pmd::xpath::value::Item;

pub struct Pmd<'m, 'a, 't> {
    pub machine: &'m Machine<'a, 't>,
}

impl Pmd<'_, '_, '_> {
    fn known(&self, node: u32) -> bool {
        (node as usize) < self.machine.tree.nodes.len()
    }
}

fn shown(value: Value) -> String {
    match value {
        Value::Text(text) => text.to_string(),
        Value::Flag(flag) => flag.to_string(),
        Value::Whole(whole) => whole.to_string(),
        Value::Real(real) => real.to_string(),
        Value::List(items) => items.join(","),
    }
}

impl Tree for Pmd<'_, '_, '_> {
    fn language(&self) -> &'static str {
        "java"
    }

    fn path(&self) -> &str {
        &self.machine.file.path
    }

    fn source(&self) -> &str {
        &self.machine.file.text
    }

    fn kind(&self, node: u32) -> Option<&str> {
        self.machine.tree.nodes.get(node as usize).map(|node| node.name)
    }

    fn range(&self, node: u32) -> Option<(u32, u32)> {
        let node = self.machine.tree.nodes.get(node as usize)?;
        Some((node.start as u32, node.end.max(node.start) as u32))
    }

    fn parent(&self, node: u32) -> Option<Option<u32>> {
        let node = self.machine.tree.nodes.get(node as usize)?;
        Some((node.parent != ROOT).then_some(node.parent))
    }

    fn children(&self, node: u32) -> Option<Vec<u32>> {
        self.machine
            .tree
            .nodes
            .get(node as usize)
            .map(|node| node.children.clone())
    }

    fn field(&self, node: u32, _field: &str) -> Option<Vec<u32>> {
        self.known(node).then(Vec::new)
    }

    fn fields(&self, node: u32) -> Option<Vec<String>> {
        self.known(node).then(Vec::new)
    }

    fn field_of(&self, node: u32) -> Option<Option<String>> {
        self.known(node).then_some(None)
    }

    fn attribute(&self, node: u32, key: &str) -> Option<Option<String>> {
        self.known(node)
            .then(|| self.machine.tree.attribute(self.machine.file, node, key).map(shown))
    }

    fn attribute_keys(&self, node: u32) -> Option<Vec<String>> {
        self.machine
            .tree
            .nodes
            .get(node as usize)
            .map(|node| node.attributes.iter().map(|(key, _)| key.to_string()).collect())
    }

    fn type_is(&self, node: u32, name: &str, exact: bool) -> Option<Answer> {
        self.known(node).then(|| {
            Answer::of(
                self.machine
                    .node_type(node)
                    .map(|_| self.machine.node_type_is(node, name, exact)),
            )
        })
    }

    fn annotated(&self, node: u32, name: &str) -> Option<Answer> {
        if !self.known(node) {
            return None;
        }
        let item = Item::Node(node);
        if self.machine.has_annotation(
            &Focus {
                item: Some(&item),
                position: 1,
                size: 1,
            },
            name,
        ) {
            return Some(Answer::Yes);
        }
        let unresolved = self
            .machine
            .declared_annotations(node)
            .into_iter()
            .any(|annotation| self.machine.node_type(annotation).is_none());
        Some(if unresolved { Answer::Unknown } else { Answer::No })
    }
}
