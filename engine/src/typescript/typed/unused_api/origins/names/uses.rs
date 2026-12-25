//! How a function or component is used: rendered, called, renamed, or handed on.
use super::Place;
use crate::typescript::typed::unused_api::origins::trace::{Followed, Trace};
use crate::typescript::typed::unused_api::syntax::{is_wrapper_call, text, unwrap_expression};
use crate::typescript::types::nodes::NodeTable;
use crate::typescript::types::tables::kind as K;
use std::collections::HashSet;
use std::rc::Rc;

/// A use of a component or a function.
pub(in super::super) enum Use {
    Tag(Place),
    Call(Place),
}

pub(in super::super) fn holder_of(table: &NodeTable, function: u32) -> Option<u32> {
    if table.kind(function) == K::FUNCTION_DECLARATION {
        return Some(function);
    }
    std::iter::successors(table.parent(function), |node| table.parent(*node))
        .find(|node| !is_wrapper_call(table, *node) && unwrap_expression(table, *node) == *node)
        .filter(|node| matches!(table.kind(*node), K::VARIABLE_DECLARATION | K::EXPORT_ASSIGNMENT))
}

enum Found {
    Tag(u32),
    Call(u32),
    /// Another declaration that stands for the same function.
    Alias(u32),
    Harmless,
}

fn use_at(table: &NodeTable, node: u32) -> Option<Found> {
    let mut value = node;
    let mut parent = table.parent(node)?;
    let holds = |name: &str| table.child(parent, name) == Some(node);
    match table.kind(parent) {
        K::JSX_OPENING_ELEMENT | K::JSX_SELF_CLOSING_ELEMENT if holds("tagName") => return Some(Found::Tag(parent)),
        K::CALL_EXPRESSION if holds("expression") => return Some(Found::Call(parent)),
        K::PROPERTY_ACCESS_EXPRESSION if holds("expression") => {
            let name = table.child(parent, "name").map(|name| text(table, name));
            let hands_on = name.is_some_and(|name| matches!(name.as_str(), "apply" | "bind" | "call" | "defaultProps"));
            return (!hands_on).then_some(Found::Harmless);
        }
        _ => {}
    }
    while is_wrapper_call(table, parent) || unwrap_expression(table, parent) != parent {
        value = parent;
        parent = table.parent(parent)?;
    }
    let is_alias = match table.kind(parent) {
        K::VARIABLE_DECLARATION => table
            .child(parent, "name")
            .is_some_and(|name| table.kind(name) == K::IDENTIFIER),
        K::EXPORT_ASSIGNMENT => value != node,
        _ => false,
    };
    if table.kind(parent) == K::EXPORT_ASSIGNMENT && !is_alias {
        return Some(Found::Harmless);
    }
    is_alias.then_some(Found::Alias(parent))
}

impl Trace<'_, '_> {
    /// The uses of a function or class that a file declares at `holder`, also behind `memo`; none when it goes to code
    /// that is not followed.
    pub(in super::super) fn uses_of(&mut self, holder: &Place) -> Followed<Rc<Vec<Use>>> {
        if let Some(known) = self.names.uses.get(holder) {
            return Ok(known.clone());
        }
        let found = self.found_uses(holder)?.map(Rc::new);
        self.names.uses.insert(holder.clone(), found.clone());
        Ok(found)
    }

    fn found_uses(&mut self, holder: &Place) -> Followed<Vec<Use>> {
        let mut uses = Vec::new();
        let (mut pending, mut seen) = (vec![holder.clone()], HashSet::new());
        while let Some(declaration) = pending.pop() {
            if !seen.insert(declaration.clone()) {
                continue;
            }
            let table = self.analysis.table(&declaration.path)?;
            let name = table
                .child(declaration.node, "name")
                .filter(|name| table.kind(*name) == K::IDENTIFIER);
            let Some(found) = self.names.places_of(self.analysis, &declaration, name)? else {
                return Ok(None);
            };
            for place in found {
                let table = self.analysis.table(&place.path)?;
                match use_at(&table, place.node) {
                    Some(Found::Tag(tag)) => uses.push(Use::Tag(place.at(tag))),
                    Some(Found::Call(call)) => uses.push(Use::Call(place.at(call))),
                    Some(Found::Alias(alias)) => pending.push(place.at(alias)),
                    Some(Found::Harmless) => {}
                    None => return Ok(None),
                }
            }
        }
        Ok(Some(uses))
    }
}
