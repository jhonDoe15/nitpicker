//! The ESTree view of a TypeScript or JavaScript file as a plugin sees it: the kinds and fields a YAML rule names.
use super::host::Tree;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::{Node, Value, View};

pub struct Estree<'f> {
    pub view: &'f View,
    pub scopes: &'f Scopes<'f, 'f>,
    pub text: &'f str,
    pub path: &'f str,
    pub typed: bool,
}

fn scalar(view: &View, value: Value) -> Option<String> {
    match value {
        Value::Bool(flag) => Some(flag.to_string()),
        Value::Number(number) => Some(number.to_string()),
        Value::Text(..) => view.text(value).map(|text| text.into_owned()),
        _ => None,
    }
}

impl<'f> Estree<'f> {
    fn at(&self, node: u32) -> Option<Node<'f>> {
        let view: &'f View = self.view;
        let found = (node < view.size()).then(|| view.at(node))?;
        (!found.kind().is_empty()).then_some(found)
    }

    fn typed(&self, value: Value) -> Vec<u32> {
        let typed = |index: u32| (!self.view.at(index).kind().is_empty()).then_some(index);
        match value {
            Value::Node(index) => typed(index).into_iter().collect(),
            Value::List(..) => self
                .view
                .items(value)
                .iter()
                .filter_map(|item| {
                    if let Value::Node(index) = item {
                        typed(*index)
                    } else {
                        None
                    }
                })
                .collect(),
            _ => Vec::new(),
        }
    }
}

impl Tree for Estree<'_> {
    fn language(&self) -> &str {
        if self.typed { "typescript" } else { "javascript" }
    }

    fn path(&self) -> &str {
        self.path
    }

    fn source(&self) -> &str {
        self.text
    }

    fn kind(&self, node: u32) -> Option<&str> {
        self.at(node).map(|node| node.kind())
    }

    fn range(&self, node: u32) -> Option<(u32, u32)> {
        self.at(node).map(|node| (node.start(), node.end()))
    }

    fn parent(&self, node: u32) -> Option<Option<u32>> {
        let node = self.at(node)?;
        Some(
            node.ancestors()
                .find(|parent| !parent.kind().is_empty())
                .map(|parent| parent.index),
        )
    }

    fn children(&self, node: u32) -> Option<Vec<u32>> {
        let mut children = Vec::new();
        self.children_into(node, &mut children).map(|()| children)
    }

    fn children_into(&self, node: u32, out: &mut Vec<u32>) -> Option<()> {
        let (view, first) = (self.view, out.len());
        let typed = |index: &u32| !view.at(*index).kind().is_empty();
        for (_, value) in self.at(node)?.fields() {
            match value {
                Value::Node(index) => out.extend(Some(index).filter(typed)),
                Value::List(..) => out.extend(
                    view.items(value)
                        .iter()
                        .filter_map(|item| {
                            if let Value::Node(index) = item {
                                Some(*index)
                            } else {
                                None
                            }
                        })
                        .filter(typed),
                ),
                _ => {}
            }
        }
        out[first..].sort_by_key(|index| (view.at(*index).start(), *index));
        Some(())
    }

    fn field(&self, node: u32, field: &str) -> Option<Vec<u32>> {
        self.at(node).map(|node| self.typed(node.get(field)))
    }

    fn fields(&self, node: u32) -> Option<Vec<String>> {
        let node = self.at(node)?;
        Some(
            node.fields()
                .filter(|(_, value)| !self.typed(*value).is_empty())
                .map(|(key, _)| key.to_string())
                .collect(),
        )
    }

    fn field_of(&self, node: u32) -> Option<Option<String>> {
        self.at(node)?;
        let Some(Some(parent)) = self.parent(node) else {
            return Some(None);
        };
        let parent = self.view.at(parent);
        Some(
            parent
                .fields()
                .find(|(_, value)| self.typed(*value).contains(&node))
                .map(|(key, _)| key.to_string()),
        )
    }

    fn attribute(&self, node: u32, key: &str) -> Option<Option<String>> {
        self.at(node).map(|node| scalar(self.view, node.get(key)))
    }

    fn attribute_keys(&self, node: u32) -> Option<Vec<String>> {
        let node = self.at(node)?;
        Some(
            node.fields()
                .filter(|(_, value)| scalar(self.view, *value).is_some())
                .map(|(key, _)| key.to_string())
                .collect(),
        )
    }

    fn imported_as(&self, node: u32) -> Option<(String, String)> {
        crate::custom::typescript::imports::stands_for(self.scopes, self.at(node)?)
    }

    fn declaration(&self, node: u32) -> Option<u32> {
        let symbol = self.scopes.referenced(self.at(node)?)?;
        self.scopes.defs(symbol).first().map(|def| def.node.index)
    }
}
