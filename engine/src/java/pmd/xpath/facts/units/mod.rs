//! When the code of a file runs: the moments of the object's or application's life at which each method, constructor
//! and initializer may run.
use super::super::eval::Machine;
use crate::java::context::Moment;
use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

mod annotations;
mod bean_inits;
mod own;
mod reach;

const KINDS: &[&str] = &[
    "MethodDeclaration",
    "ConstructorDeclaration",
    "Initializer",
    "FieldDeclaration",
];
/// How often a helper may take over the moments of its callers, for helpers that call helpers.
const ROUNDS: usize = 8;

/// The code that runs as one piece: a method, constructor, initializer or field initializer.
#[derive(Clone, Default, PartialEq)]
pub struct Unit {
    pub moments: BTreeSet<Moment>,
    /// Runs once per instance (a constructor, an instance initializer or field initializer, or a helper only they
    /// call).
    pub per_instance: bool,
    /// Runs once, when the class is loaded (a static initializer or static field initializer, or a helper only they
    /// call).
    pub class_init: bool,
}

/// The units of one file, by the node that declares each.
#[derive(Default)]
pub struct FileContext {
    units: HashMap<u32, Unit>,
}

/// A private method with no moment of its own, which runs when its callers do.
struct Helper {
    id: u32,
    body: u32,
    name: Arc<str>,
}

struct Call {
    id: u32,
    name: Arc<str>,
    /// Called on the object itself, and right away.
    placed: bool,
}

impl Unit {
    /// Moments every one of the callers has.
    fn shared(callers: &[&Unit]) -> Self {
        let Some((first, others)) = callers.split_first() else {
            return Self::default();
        };
        Self {
            moments: others.iter().fold(first.moments.clone(), |all, unit| {
                all.intersection(&unit.moments).copied().collect()
            }),
            per_instance: callers.iter().any(|unit| unit.per_instance),
            class_init: callers.iter().all(|unit| unit.class_init),
        }
    }
}

impl Machine<'_, '_> {
    fn build_context(&self) -> FileContext {
        let bound = self.init_methods();
        let declared = KINDS.iter().flat_map(|kind| self.all_named(kind));
        let mut units: HashMap<u32, Unit> = declared.map(|id| (id, self.own_unit(id, &bound))).collect();
        let helpers = self.helpers(&units);
        let calls = self.calls();
        for _ in 0..ROUNDS {
            let mut changed = false;
            for helper in &helpers {
                let inherited = self.inherited(helper, &calls, &units);
                let before = units.insert(helper.id, inherited);
                changed |= before.as_ref() != units.get(&helper.id);
            }
            if !changed {
                break;
            }
        }
        FileContext { units }
    }

    fn all_named(&self, kind: &str) -> impl Iterator<Item = u32> + '_ {
        self.tree.named.get(kind).into_iter().flatten().copied()
    }

    fn helpers(&self, units: &HashMap<u32, Unit>) -> Vec<Helper> {
        self.all_named("MethodDeclaration")
            .filter(|id| units[id].moments.is_empty())
            .filter(|id| self.text_of(*id, "Visibility").as_deref() == Some("private"))
            .filter_map(|id| {
                Some(Helper {
                    id,
                    body: self.parent(id),
                    name: self.text_of(id, "Name")?,
                })
            })
            .collect()
    }

    fn calls(&self) -> Vec<Call> {
        ["MethodCall", "MethodReference"]
            .iter()
            .flat_map(|kind| self.all_named(kind))
            .filter_map(|id| {
                Some(Call {
                    id,
                    name: self.text_of(id, "MethodName")?,
                    placed: self.is_own_call(id) && (self.name(id) == "MethodCall" || self.handed_now(id)),
                })
            })
            .collect()
    }

    /// What every caller of a helper shares; nothing when one of them runs at an unknown time.
    fn inherited(&self, helper: &Helper, calls: &[Call], units: &HashMap<u32, Unit>) -> Unit {
        let callers: Option<Vec<&Unit>> = calls
            .iter()
            .filter(|call| call.name == helper.name && self.may_call(call, helper.body))
            .map(|call| {
                let unit = if call.placed { self.unit_of(call.id) } else { None };
                unit.filter(|unit| *unit != helper.id).and_then(|unit| units.get(&unit))
            })
            .collect();
        callers.map_or_default(|callers| Unit::shared(&callers))
    }

    fn may_call(&self, call: &Call, body: u32) -> bool {
        if call.placed {
            call.id > body && call.id <= self.tree.last[body as usize]
        } else {
            self.may_reach(call.id, body)
        }
    }

    fn context(&self) -> &FileContext {
        self.context.get_or_init(|| self.build_context())
    }

    /// The unit whose code a node is in, when it runs with it.
    pub fn around(&self, node: u32) -> Option<&Unit> {
        self.context().units.get(&self.unit_of(node)?)
    }

    /// `nitpicker:runsAt(name, ...)`: the code at the node runs only at one of the named moments.
    pub fn runs_at(&self, node: u32, names: &[String]) -> bool {
        let wanted = wanted(names);
        let unit = match self.name(node) {
            "MethodDeclaration" | "ConstructorDeclaration" | "Initializer" => self.context().units.get(&node),
            _ => self.around(node),
        };
        unit.is_some_and(|unit| {
            unit.moments.iter().any(|moment| wanted.contains(moment))
                || (wanted.contains(&Moment::Init) && unit.class_init)
        })
    }
}

pub fn wanted(names: &[String]) -> BTreeSet<Moment> {
    names
        .iter()
        .filter_map(|name| Moment::named(name))
        .flatten()
        .copied()
        .collect()
}
