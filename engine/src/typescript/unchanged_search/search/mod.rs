//! Whether a function searches a graph or tree that it is given.
mod apart;
mod climb;
mod recursion;
mod worklist;

use super::code::{FunctionId, Id, Item, Kind};
use super::flow::Flow;
use super::flow::trace::{EACH, LOOKED_UP, NAMED, Origin, Trail, Trails, after};
use super::world::calls::{Called, runs_for_each};
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};

/// How many functions one question looks at.
const MAX_FUNCTIONS: usize = 60;

pub type Target = (usize, FunctionId);

/// A search: the function that does it, and what the graph or tree is reached from.
#[derive(Clone, Debug)]
pub struct Search {
    pub by: Target,
    pub over: BTreeSet<Origin>,
}

pub struct Searches<'f> {
    pub flow: &'f Flow,
    known: RefCell<HashMap<Target, Option<Search>>>,
}

/// A call that a function makes, and the trails of what it passes to each parameter.
pub struct Passed {
    pub to: Target,
    pub call: Option<Id>,
    pub receiver: Option<Id>,
    pub given: Vec<(usize, Id, Trails)>,
}

fn goes_deeper(steps: u8) -> bool {
    steps & EACH != 0 && steps & (NAMED | LOOKED_UP) != 0
}

impl<'f> Searches<'f> {
    pub fn new(flow: &'f Flow) -> Searches<'f> {
        Searches {
            flow,
            known: RefCell::default(),
        }
    }

    /// The nodes that run when a piece of code runs, with the callbacks that list methods take.
    pub fn running(&self, module: usize, region: Id) -> Vec<Id> {
        let code = self.flow.world.module(module);
        let mut found = Vec::new();
        let mut left = vec![region];
        while let Some(region) = left.pop() {
            for id in code.run_in(region) {
                found.push(id);
                if let Kind::Function(function) = code.kind(id)
                    && id != region
                    && let Some((call, _)) = self.flow.world.handed_to(module, *function)
                    && matches!(
                        self.flow.world.called(module, call),
                        Called::Method { .. } | Called::Global { .. }
                    )
                {
                    left.push(id);
                }
            }
        }
        found
    }

    /// A graph or tree that the code writes out has its size there.
    pub fn can_grow(&self, origin: &Origin) -> bool {
        match origin {
            Origin::Variable(module, symbol) => !self.flow.world.is_fixed_symbol(*module, *symbol),
            Origin::Parameter(..) | Origin::This | Origin::Given(..) => true,
        }
    }

    fn passed(&self, (module, function): Target) -> Vec<Passed> {
        let world = &self.flow.world;
        let code = world.module(module);
        let mut found = Vec::new();
        for id in self.running(module, code.function(function).node) {
            let Kind::Call { given, .. } = code.kind(id) else {
                continue;
            };
            match world.called(module, id) {
                Called::Project {
                    module: home,
                    function,
                    receiver,
                } => {
                    let trail = |(index, item): (usize, &Item)| {
                        let trails = self.flow.trails(module, item.value);
                        (
                            index,
                            item.value,
                            if item.spread { after(trails, EACH) } else { trails },
                        )
                    };
                    let given = given.iter().enumerate().map(trail).collect();
                    found.push(Passed {
                        to: (home, function),
                        call: Some(id),
                        receiver,
                        given,
                    });
                }
                Called::Method { object, name } if runs_for_each(&name) => {
                    let named = given
                        .first()
                        .filter(|item| !matches!(code.kind(item.value), Kind::Function(_)));
                    let Some(to) = named.and_then(|item| self.flow.callback(module, item.value)) else {
                        continue;
                    };
                    let place = usize::from(name.starts_with("reduce"));
                    let element = after(self.flow.trails(module, object), EACH);
                    found.push(Passed {
                        to,
                        call: None,
                        receiver: None,
                        given: vec![(place, object, element)],
                    });
                }
                _ => {}
            }
        }
        found
    }

    pub fn of(&self, target: Target) -> Option<Search> {
        if let Some(known) = self.known.borrow().get(&target) {
            return known.clone();
        }
        self.known.borrow_mut().insert(target, None);
        if self.flow.world.is_spent() {
            return None;
        }
        let found = self.own(target).or_else(|| self.inner(target));
        self.known.borrow_mut().insert(target, found.clone());
        found
    }

    fn own(&self, target: Target) -> Option<Search> {
        let mut over = self.worklists(target);
        over.extend(self.climbs(target));
        over.extend(self.recursions(target));
        over.retain(|origin| self.can_grow(origin));
        (!over.is_empty()).then_some(Search { by: target, over })
    }

    /// The search of a function that this one calls with something it was given.
    fn inner(&self, target: Target) -> Option<Search> {
        self.passed(target)
            .into_iter()
            .filter(|passed| passed.to != target)
            .find_map(|passed| {
                let inner = self.of(passed.to)?;
                let from = |origin: &Origin| -> Trails {
                    match origin {
                        Origin::Parameter(home, function, index) if (*home, *function) == passed.to => {
                            let given = passed.given.iter().find(|(place, ..)| place == index);
                            given.map_or_else(Trails::new, |(_, _, trails)| trails.clone())
                        }
                        Origin::This => match passed.receiver {
                            Some(object) => self.flow.trails(target.0, object),
                            None => Trails::new(),
                        },
                        other => Trails::from([Trail {
                            origin: *other,
                            steps: 0,
                        }]),
                    }
                };
                let over = inner.over.iter().flat_map(from).map(|trail| trail.origin);
                let over: BTreeSet<Origin> = over.filter(|origin| self.can_grow(origin)).collect();
                (!over.is_empty()).then_some(Search { by: inner.by, over })
            })
    }

    /// Whether a call searches something that can grow, and which function does it.
    pub fn at(&self, module: usize, call: Id) -> Option<(Target, Search)> {
        let world = &self.flow.world;
        let Called::Project {
            module: home,
            function,
            receiver,
        } = world.called(module, call)
        else {
            return None;
        };
        let code = world.module(module);
        let Kind::Call { given, .. } = code.kind(call) else {
            return None;
        };
        let search = self.of((home, function))?;
        let grows = search.over.iter().any(|origin| match origin {
            Origin::Parameter(of, by, index) if (*of, *by) == (home, function) => match given.get(*index) {
                Some(item) => !world.is_fixed(module, item.value),
                None => given
                    .iter()
                    .any(|item| item.spread && !world.is_fixed(module, item.value)),
            },
            Origin::This => receiver.is_some_and(|object| !world.is_fixed(module, object)),
            _ => true,
        });
        grows.then_some(((home, function), search))
    }
}
