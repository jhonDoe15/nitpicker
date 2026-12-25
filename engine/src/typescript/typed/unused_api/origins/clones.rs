//! `cloneElement(...)` calls, which give the props of a component without a tag for it.
use super::names::{Names, Place, Use};
use super::trace::{BELOW, Item, Sources, Trace};
use super::values::{Value, value_of};
use crate::typescript::typed::unused_api::Analysis;
use std::collections::HashSet;
use std::rc::Rc;

/// How often all calls are looked at again, because one may clone what another one gives.
const ROUNDS: usize = 5;

/// A call that gives an element more props or other children.
#[derive(Clone)]
pub(super) struct Clone {
    pub call: Place,
    /// The opening tags of the elements that it is known to copy.
    copied: HashSet<Place>,
    /// Whether it may copy any other element too.
    is_open: bool,
}

impl Clone {
    pub fn new(call: Place) -> Clone {
        Clone {
            call,
            copied: HashSet::new(),
            is_open: false,
        }
    }
}

/// Finds the elements that each call copies.
pub(super) fn settle_clones(analysis: &mut Analysis, names: &mut Names) -> Result<(), String> {
    for _ in 0..ROUNDS {
        let mut is_settled = true;
        for index in 0..names.clones.len() {
            let known = names.clones[index].clone();
            let table = analysis.table(&known.call.path)?;
            let Value::Cloned { element, .. } = value_of(&table, known.call.node) else {
                continue;
            };
            let Sources { elements, is_open } = Trace::new(analysis, names).sources_of(known.call.at(element))?;
            let copied: HashSet<Place> = elements.into_iter().collect();
            is_settled &= copied == known.copied && is_open == known.is_open;
            names.clones[index] = Clone {
                copied,
                is_open,
                ..known
            };
        }
        if is_settled {
            return Ok(());
        }
    }
    names.clones.iter_mut().for_each(|clone| clone.is_open = true);
    Ok(())
}

impl Trace<'_, '_> {
    /// What clones add to the props of a component, by its uses; the types tell which objects that are not written out
    /// have a prop.
    pub(super) fn cloned(&mut self, uses: &Rc<Vec<Use>>, names: &[String]) -> Result<Vec<Item>, String> {
        let Some(name) = names.first() else {
            return Ok(Vec::new());
        };
        let mut found = Vec::new();
        for index in 0..self.names.clones.len() {
            let clone = &self.names.clones[index];
            let is_copied = |used: &Use| matches!(used, Use::Tag(tag) if clone.copied.contains(tag));
            if !clone.is_open && !uses.iter().any(is_copied) {
                continue;
            }
            let call = clone.call.clone();
            let table = self.analysis.table(&call.path)?;
            let Value::Cloned { props, children, .. } = value_of(&table, call.node) else {
                continue;
            };
            if name == "children" || name == BELOW {
                let inner = if name == BELOW { names } else { &names[1..] };
                found.extend(children.iter().map(|child| Item::new(call.at(*child), inner)));
            }
            if let Some(props) = props.map(|props| call.at(props)) {
                let is_unlikely = name != BELOW && !self.may_have(&props, name)?;
                found.push(Item {
                    is_unlikely,
                    ..Item::new(props, names)
                });
            }
        }
        Ok(found)
    }
}
