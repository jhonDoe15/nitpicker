//! Which monitors are certainly held where some code of a class runs.
use super::super::super::changes::Use;
use super::super::fields::{Field, Kind};
use super::super::{BODIES, ELSEWHERE, Monitor, UNITS};
use crate::java::pmd::tree::ROOT;
use crate::java::pmd::xpath::eval::Machine;
use std::collections::BTreeSet;

/// The monitors held where some code runs; `Never` for a private helper nothing calls.
#[derive(Clone, PartialEq, Debug)]
enum Held {
    Never,
    Under(BTreeSet<Monitor>),
}

impl Held {
    fn none() -> Self {
        Held::Under(BTreeSet::new())
    }

    fn holds(&self, monitor: Monitor) -> bool {
        match self {
            Held::Never => true,
            Held::Under(all) => all.contains(&monitor),
        }
    }

    fn meet(self, other: Held) -> Held {
        match (self, other) {
            (Held::Never, other) | (other, Held::Never) => other,
            (Held::Under(left), Held::Under(right)) => Held::Under(left.intersection(&right).copied().collect()),
        }
    }
}

/// Looks at every use of one field in its class for the monitor that guards it.
pub struct Guard<'m, 'a, 'b> {
    machine: &'m Machine<'a, 'b>,
    body: u32,
    monitor: Monitor,
    visiting: BTreeSet<u32>,
}

impl<'m, 'a, 'b> Guard<'m, 'a, 'b> {
    pub fn new(machine: &'m Machine<'a, 'b>, body: u32, monitor: Monitor) -> Self {
        Self {
            machine,
            body,
            monitor,
            visiting: BTreeSet::new(),
        }
    }

    /// Every use of the field in the class outside its construction runs under the monitor; a concurrent collection
    /// may also be read without it. No use hands a collection out.
    pub fn guards(&mut self, name: &str, field: Field) -> bool {
        let machine = self.machine;
        let mut uses = machine
            .accesses(self.body, name)
            .filter(|access| !machine.is_locked(*access));
        uses.all(|access| {
            let Some(unit) = machine.nearest_unit(access) else {
                return false;
            };
            self.builds(access, unit, field.is_static)
                || (machine.on_own_object(access, unit, name) && self.guarded(access, field))
        })
    }

    fn guarded(&mut self, access: u32, field: Field) -> bool {
        let effect = self.machine.use_of(access);
        if effect == Use::Escape && field.kind != Kind::Scalar {
            return false;
        }
        let read_freely = matches!(field.kind, Kind::Collection { concurrent: true, .. }) && effect == Use::Read;
        read_freely || self.held_at(access, field.is_static).holds(self.monitor)
    }

    /// Code of the class itself that runs while the object (or the class) is being built.
    fn builds(&self, node: u32, unit: u32, is_static: bool) -> bool {
        let machine = self.machine;
        machine.parent(unit) == self.body && machine.constructs(unit, is_static) && !machine.deferred(node, unit)
    }

    /// The monitors certainly held where a node runs: those around it in its unit, and for a private helper those
    /// every caller of it holds.
    fn held_at(&mut self, node: u32, is_static: bool) -> Held {
        let machine = self.machine;
        let Some((unit, mut monitors)) = machine.held_around(node) else {
            return Held::none();
        };
        let helper = machine.name(unit) == "MethodDeclaration"
            && machine.text_of(unit, "Visibility").as_deref() == Some("private")
            && machine.parent(unit) == self.body;
        if !helper {
            return Held::Under(monitors);
        }
        if !self.visiting.insert(unit) {
            return Held::none();
        }
        let callers = self.held_by_callers(unit, is_static);
        self.visiting.remove(&unit);
        match callers {
            Held::Never => Held::Never,
            Held::Under(inherited) => {
                monitors.extend(inherited);
                Held::Under(monitors)
            }
        }
    }

    fn held_by_callers(&mut self, helper: u32, is_static: bool) -> Held {
        let machine = self.machine;
        let Some(name) = machine.text_of(helper, "Name") else {
            return Held::none();
        };
        let outermost = std::iter::successors(Some(machine.parent(self.body)), |class| machine.above(*class));
        let scope = outermost.last().unwrap_or(self.body);
        let calls = machine.below(scope).filter(|call| {
            matches!(machine.name(*call), "MethodCall" | "MethodReference")
                && machine.text_of(*call, "MethodName").as_deref() == Some(&*name)
        });
        calls.fold(Held::Never, |held, call| {
            held.meet(self.held_by_call(call, helper, is_static))
        })
    }

    /// What a call that may be one of the helper holds; `Never` for one that is not, or that runs before anyone else
    /// sees the object.
    fn held_by_call(&mut self, call: u32, helper: u32, is_static: bool) -> Held {
        let machine = self.machine;
        let own = machine.name(call) == "MethodCall" && machine.is_own_call(call);
        let reached = machine.own_helper(call, self.body);
        if own && (reached.is_some_and(|reached| reached != helper) || machine.elsewhere(call, self.body)) {
            return Held::Never;
        }
        if !own || reached.is_none() {
            return Held::none();
        }
        let unit = machine.nearest_unit(call);
        if unit.is_some_and(|unit| self.builds(call, unit, is_static)) {
            Held::Never
        } else {
            self.held_at(call, is_static)
        }
    }
}

impl Machine<'_, '_> {
    /// The node is what a `synchronized` block locks.
    fn is_locked(&self, node: u32) -> bool {
        self.above(node)
            .is_some_and(|up| self.name(up) == "SynchronizedStatement" && self.first_kid(up) == Some(node))
    }

    /// The monitors held by the code a node runs in, up to its unit, with the unit; `None` inside code that runs at
    /// another time.
    fn held_around(&self, node: u32) -> Option<(u32, BTreeSet<Monitor>)> {
        let mut monitors = BTreeSet::new();
        let mut at = node;
        loop {
            let up = self.parent(at);
            if up == ROOT || ELSEWHERE.contains(&self.name(up)) || BODIES.contains(&self.name(up)) {
                return None;
            }
            match self.name(up) {
                "SynchronizedStatement" if self.first_kid(up) != Some(at) => {
                    if let Some(monitor) = self.block_monitor(up) {
                        monitors.insert(monitor);
                    }
                }
                name if UNITS.contains(&name) => {
                    monitors.extend(self.method_monitor(up));
                    return Some((up, monitors));
                }
                _ => {}
            }
            at = up;
        }
    }
}
