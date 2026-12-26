use crate::rust::rules::support::{View, arguments, callee, calls, receiver};
use std::collections::HashMap;

pub struct Callers<'f>(HashMap<&'f str, Vec<u32>>);

impl<'f> Callers<'f> {
    pub fn of(view: &View<'f>) -> Callers<'f> {
        let mut found: HashMap<&'f str, Vec<u32>> = HashMap::new();
        for call in calls(view, 0) {
            if let Some(name) = callee(view, call) {
                found.entry(name).or_default().push(call);
            }
        }
        Callers(found)
    }

    pub fn given(&self, view: &View<'f>, function: u32, parameter: u32) -> Option<Vec<u32>> {
        let name = view.text(view.field(function, "name")?);
        let written = view.children(view.parent(parameter)?);
        let bound = written.iter().any(|child| view.kind(*child) == "self_parameter");
        let places: Vec<u32> = written
            .iter()
            .copied()
            .filter(|child| view.kind(*child) == "parameter")
            .collect();
        let place = places.iter().position(|other| *other == parameter)?;
        let calls = self
            .0
            .get(name)?
            .iter()
            .filter(|call| receiver(view, **call).is_some() == bound);
        let given = calls
            .map(|call| arguments(view, *call))
            .filter(|given| given.len() == places.len());
        Some(given.map(|given| given[place]).collect())
    }
}

pub fn open_to_others(view: &View, function: u32) -> bool {
    let shown = view
        .children(function)
        .iter()
        .any(|child| view.kind(*child) == "visibility_modifier");
    let holder = view.parent(function).and_then(|body| view.parent(body));
    let promised = holder.is_some_and(|item| view.kind(item) == "trait_item" || view.field(item, "trait").is_some());
    shown || promised
}
