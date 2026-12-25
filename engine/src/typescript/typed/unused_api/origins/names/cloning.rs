//! The calls of `cloneElement`, also by a name that a file gives it: `import { cloneElement as copy }`.
use super::{Names, Place};
use crate::typescript::typed::unused_api::origins::clones::Clone;
use crate::typescript::typed::unused_api::origins::values::{CLONING, Value, cloned_value, value_of};
use crate::typescript::typed::unused_api::syntax::{callee_name, text};
use crate::typescript::types::nodes::{NodeTable, ROOT};
use crate::typescript::types::tables::kind as K;
use std::collections::HashSet;
use std::rc::Rc;

/// The other name that a declaration gives `cloneElement`.
fn alias_at(table: &NodeTable, node: u32) -> Option<String> {
    let own = match table.kind(node) {
        K::IMPORT_SPECIFIER | K::BINDING_ELEMENT => table.child(node, "propertyName"),
        K::VARIABLE_DECLARATION => table.child(node, "initializer"),
        _ => None,
    };
    own.filter(|own| callee_name(table, *own).as_deref() == Some(CLONING))
        .and_then(|_| table.child(node, "name"))
        .filter(|name| table.kind(*name) == K::IDENTIFIER)
        .map(|name| text(table, name))
}

impl Names {
    /// Notes the calls of a file that give an element more props or other children.
    pub(super) fn add_clones(&mut self, table: &NodeTable, path: &Rc<str>) {
        let nodes = || (ROOT..table.count()).filter(|node| !table.is_reparsed(*node));
        let aliases: HashSet<String> = nodes().filter_map(|node| alias_at(table, node)).collect();
        self.cloning.insert(path.clone(), aliases);
        for node in nodes().filter(|node| table.kind(*node) == K::CALL_EXPRESSION) {
            let call = Place {
                path: path.clone(),
                node,
            };
            if table.listed(node, "arguments").len() > 1 && self.is_clone(table, &call) {
                self.clones.push(Clone::new(call));
            }
        }
    }

    fn is_clone(&self, table: &NodeTable, call: &Place) -> bool {
        let callee = table.child(call.node, "expression");
        let Some(name) = callee.and_then(|callee| callee_name(table, callee)) else {
            return false;
        };
        name == CLONING || self.cloning.get(&call.path).is_some_and(|names| names.contains(&name))
    }

    /// What is known of an expression from its own file.
    pub fn value_of(&self, table: &NodeTable, place: &Place) -> Value {
        match value_of(table, place.node) {
            Value::Called(_) if self.is_clone(table, place) => cloned_value(table, place.node),
            value => value,
        }
    }
}
