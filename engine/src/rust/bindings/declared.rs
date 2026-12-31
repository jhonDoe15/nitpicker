//! Where each name is bound inside one function, kept with the file's tree so a lookup walks the function only once.
use super::scopes::{binds, pattern_of};
use crate::rust::rules::support::View;
use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;

/// The bindings of each name in document order: where the name is visible, and the node that declares it.
pub type Declared = HashMap<String, Vec<(Range<usize>, u32)>>;

pub fn declared(view: &View, function: u32) -> Rc<Declared> {
    if let Some(found) = view.declared.borrow().get(&function) {
        return found.clone();
    }
    let mut names = Declared::new();
    for node in view.below(function) {
        let Some((holder, pattern, scope)) = pattern_of(view, node) else {
            continue;
        };
        let closure = view
            .parent(holder)
            .filter(|list| view.kind(*list) == "closure_parameters");
        let found = closure.unwrap_or(holder);
        for inner in view.below(pattern).filter(|inner| binds(view, *inner)) {
            let held = names.entry(view.text(inner).to_string()).or_default();
            held.push((scope.clone(), found));
        }
    }
    let names = Rc::new(names);
    view.declared.borrow_mut().insert(function, names.clone());
    names
}
