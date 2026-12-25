use super::{RACES, TIMERS, futures, names_a_timer, off, select, starts_a_timer, waits_with_a_limit};
use crate::rust::bindings::Bindings;
use crate::rust::rules::support::{View, callee, receiver};
use crate::rust::rules::timeouts::flow::{Covered, Reach, Values};
use std::collections::HashSet;
use std::rc::Rc;

pub struct Under {
    pub(super) bindings: Rc<Bindings>,
    pub(super) values: Values,
    pub covered: HashSet<u32>,
}

impl Under {
    pub fn of(view: &View) -> Under {
        let bindings = view.bindings();
        let values = Values::of(view, &bindings);
        let regions = view
            .all()
            .flat_map(|node| limited(view, &bindings, &values, node))
            .collect();
        let covered = Covered::of(view, &bindings, &values, regions);
        Under {
            bindings,
            values,
            covered,
        }
    }
}

fn timer(view: &View, bindings: &Bindings, values: &Values, node: u32) -> bool {
    names_a_timer(view.text(node)) || made_before(view, bindings, values, node)
}

pub fn made_before(view: &View, bindings: &Bindings, values: &Values, node: u32) -> bool {
    view.below(node)
        .filter_map(|name| bindings.resolve(name))
        .any(|binding| {
            let kind = view.field(binding.holder, "type").map_or("", |kind| view.text(kind));
            TIMERS.iter().any(|word| kind.contains(word))
                || values
                    .taken(binding.node)
                    .iter()
                    .any(|value| starts_a_timer(view, *value))
        })
}

pub fn may_limit(view: &View) -> bool {
    let timers = names_a_timer(&view.file.text);
    view.all().any(|node| match view.kind(node) {
        "call_expression" => {
            callee(view, node).is_some_and(|name| waits_with_a_limit(name) || timers && RACES.contains(&name))
        }
        _ => timers && select(view, node),
    })
}

fn limited(view: &View, bindings: &Bindings, values: &Values, node: u32) -> Vec<(u32, Reach)> {
    let timed = |future: &u32| timer(view, bindings, values, *future);
    if select(view, node) {
        let futures = futures(view, node);
        let raced = futures.iter().any(timed);
        return futures
            .into_iter()
            .filter(|_| raced)
            .map(|future| (future, Reach::Under))
            .collect();
    }
    let Some(name) = callee(view, node).filter(|_| view.kind(node) == "call_expression") else {
        return Vec::new();
    };
    let limit = waits_with_a_limit(name) && !off(view, node);
    let awaited = view
        .parent(node)
        .is_some_and(|outer| view.kind(outer) == "await_expression");
    match receiver(view, node) {
        Some(on) if limit && !awaited => vec![(on, Reach::Chain)],
        _ if limit || RACES.contains(&name) && timed(&node) => vec![(node, Reach::Under)],
        _ => Vec::new(),
    }
}
