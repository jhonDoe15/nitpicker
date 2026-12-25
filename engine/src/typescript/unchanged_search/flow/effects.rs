//! What running a piece of code writes, reads and calls, also through the functions of the project that it calls.
use super::values::{Root, Value};
use super::{Flow, Grows};
use crate::typescript::unchanged_search::code::{FunctionId, Id, Item, Kind, Literal, Role, Symbol, Turns};
use crate::typescript::unchanged_search::world::Meaning;
use crate::typescript::unchanged_search::world::calls::{Called, Does, changes, runs_for_each};
use std::collections::BTreeSet;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Effects {
    pub writes: BTreeSet<Root>,
    /// Variables that get another value.
    pub assigns: BTreeSet<(usize, Symbol)>,
    pub reads: BTreeSet<(usize, Symbol)>,
    /// Private fields of the class itself that are read.
    pub fields: BTreeSet<Root>,
    /// `this` is handed on as a whole.
    pub hands_on_this: bool,
    /// Parameters that are called.
    pub calls: BTreeSet<(usize, FunctionId, usize)>,
    pub is_unread: bool,
    pub waits: bool,
    /// Hands over an element and goes on when the next one is asked for.
    pub yields: bool,
    pub logs: bool,
    /// Reads the clock or chance.
    pub varies: bool,
}

impl Effects {
    /// Code that cannot be followed. Nothing else is said about it, because it may do anything.
    fn unread() -> Effects {
        Effects {
            is_unread: true,
            ..Effects::default()
        }
    }

    /// Everything it does can be followed.
    pub fn is_known(&self) -> bool {
        !self.is_unread && !self.waits && !self.yields && self.calls.is_empty()
    }
}

impl Grows for Effects {
    fn grow(&mut self, other: Effects) {
        self.writes.extend(other.writes);
        self.assigns.extend(other.assigns);
        self.reads.extend(other.reads);
        self.fields.extend(other.fields);
        self.calls.extend(other.calls);
        self.hands_on_this |= other.hands_on_this;
        self.is_unread |= other.is_unread;
        self.waits |= other.waits;
        self.yields |= other.yields;
        self.logs |= other.logs;
        self.varies |= other.varies;
    }
}

impl Flow {
    /// What a piece of code does when it runs. Functions made in it run later, unless a list method takes them.
    pub fn effects(&self, module: usize, region: Id) -> Effects {
        self.solved(|| self.region(module, region))
    }

    pub fn effects_of(&self, module: usize, function: FunctionId) -> Effects {
        self.solved(|| self.summary(module, function))
    }

    pub(super) fn region(&self, module: usize, region: Id) -> Effects {
        self.deeper(Effects::unread(), || {
            let code = self.world.module(module);
            let mut found = Effects::default();
            for id in code.run_in(region) {
                self.node(module, id, &mut found);
                if found.is_unread {
                    return Effects::unread();
                }
            }
            found
        })
    }

    fn written(&self, module: usize, target: Id, found: &mut Effects) {
        let code = self.world.module(module);
        match code.kind(target) {
            Kind::Name(symbol) => {
                found.assigns.insert((module, *symbol));
            }
            Kind::Member { object, .. } | Kind::Index { object, .. } => {
                found.writes.extend(self.value_at(module, *object).top);
            }
            Kind::Targets(targets) => targets.iter().for_each(|target| self.written(module, *target, found)),
            _ => found.is_unread = true,
        }
    }

    fn node(&self, module: usize, id: Id, found: &mut Effects) {
        let code = self.world.module(module);
        match code.kind(id) {
            Kind::Assign { target, .. } | Kind::Step(target) | Kind::Delete(target) => {
                self.written(module, *target, found);
            }
            Kind::Loop {
                turns: Turns::Of { waits: true, .. },
                ..
            }
            | Kind::Await(_) => found.waits = true,
            Kind::Yield(_) => found.yields = true,
            Kind::Member { object, name } => self.accessed(module, *object, name, found),
            Kind::Unread(_) => found.is_unread = true,
            Kind::Name(symbol) => {
                if !matches!(code.symbols[*symbol].role, Role::Function(_) | Role::Class(_)) {
                    found.reads.insert((module, *symbol));
                }
            }
            Kind::This => match code.kind(code.parent(id)) {
                Kind::Member { object, name } => match self.own_field(module, *object, name) {
                    Some(field) => drop(found.fields.insert(field)),
                    None => found.hands_on_this |= !self.is_kept_apart(module, *object, name),
                },
                _ => found.hands_on_this = true,
            },
            Kind::Call { given, .. } => self.call(module, id, given, found),
            _ => {}
        }
    }

    /// A function that is handed to a call which runs it right away.
    fn run(&self, module: usize, item: &Item, must_read: bool, found: &mut Effects) {
        let code = self.world.module(module);
        if let Kind::Function(function) = code.kind(item.value) {
            let waits = code.function(*function).waits;
            found.grow(self.region(module, item.value));
            found.waits |= waits;
            return;
        }
        if let Some((home, function)) = self.callback(module, item.value) {
            let mut summary = self.summary(home, function);
            let foreign = |root: &Root| root.parameter().is_some_and(|(of, by, _)| (of, by) == (home, function));
            if summary.writes.iter().any(foreign) {
                summary.writes.insert(Root::Outside);
            }
            summary.is_unread |= summary.calls.iter().any(|(of, by, _)| (*of, *by) == (home, function));
            return found.grow(summary);
        }
        match code.kind(item.value) {
            Kind::Global(name) => found.is_unread |= !matches!(name.as_str(), "Boolean" | "String" | "Number"),
            Kind::Name(symbol) => match self.world.parameter(module, *symbol) {
                Called::Parameter(function, index) if must_read => {
                    found.calls.insert((module, function, index));
                }
                _ => found.is_unread |= must_read,
            },
            _ => found.is_unread |= must_read,
        }
    }

    /// A pattern with the flag `g` or `y` starts its next match where the last one stopped.
    fn moves_on(&self, module: usize, object: Id, name: &str) -> bool {
        if name != "test" && name != "exec" || matches!(self.world.module(module).kind(object), Kind::Literal(_)) {
            return false;
        }
        let Meaning::Value(home, value) = self.world.meaning(module, object) else {
            return true;
        };
        !matches!(
            self.world.module(home).kind(value),
            Kind::Literal(Literal::Pattern { remembers: false })
        )
    }

    fn call(&self, module: usize, id: Id, given: &[Item], found: &mut Effects) {
        let code = self.world.module(module);
        let is_function = |item: &&Item| matches!(code.kind(item.value), Kind::Function(_));
        match self.world.called(module, id) {
            Called::Method { object, name } => {
                if changes(&name) || self.moves_on(module, object, &name) {
                    found.writes.extend(self.value_at(module, object).top);
                }
                if let Some(first) = given.first().filter(|_| runs_for_each(&name)) {
                    self.run(module, first, true, found);
                } else {
                    given
                        .iter()
                        .filter(is_function)
                        .for_each(|item| self.run(module, item, true, found));
                }
            }
            Called::Global { name, does } => {
                match does {
                    Does::Writes => {
                        let first = given
                            .first()
                            .map_or_else(Value::default, |item| self.value_at(module, item.value));
                        found.writes.extend(first.top);
                    }
                    Does::Varies => found.varies = true,
                    Does::Logs => found.logs = true,
                    Does::Nothing => {}
                }
                let callback = given.get(1).filter(|_| name == "Array.from");
                callback
                    .into_iter()
                    .for_each(|item| self.run(module, item, true, found));
                let written = given.iter().filter(is_function).filter(|_| callback.is_none());
                written.for_each(|item| self.run(module, item, true, found));
            }
            Called::Project {
                module: home,
                function,
                receiver,
            } => {
                self.called_function(module, id, given, (home, function), receiver, found);
            }
            Called::Class { module: home, class } => {
                let built = self.world.module(home);
                let class = &built.classes[class];
                found.is_unread |= class.extends;
                for field in class.fields.iter().filter_map(|field| field.value) {
                    if !matches!(built.kind(field), Kind::Function(_)) {
                        found.is_unread |= !self.region(home, field).is_known();
                    }
                }
                if let Some(constructor) = class.constructor {
                    let mut inner = Effects::default();
                    self.called_function(module, id, given, (home, constructor), None, &mut inner);
                    inner.writes.remove(&Root::Outside);
                    inner.hands_on_this = false;
                    inner.fields.clear();
                    let summary = self.summary(home, constructor);
                    if summary.writes.contains(&Root::Outside) {
                        inner.writes.insert(Root::Outside);
                    }
                    found.grow(inner);
                }
            }
            Called::Parameter(function, index) => drop(found.calls.insert((module, function, index))),
            Called::Unread => found.is_unread = true,
        }
    }

    fn called_function(
        &self,
        module: usize,
        id: Id,
        given: &[Item],
        to: (usize, FunctionId),
        receiver: Option<Id>,
        found: &mut Effects,
    ) {
        let mut summary = self.summary(to.0, to.1);
        let own_this = receiver.is_some_and(|object| matches!(self.world.module(module).kind(object), Kind::This));
        for root in std::mem::take(&mut summary.writes) {
            found
                .writes
                .extend(self.seen_by_caller(module, id, to, receiver, root).top);
        }
        if !own_this {
            summary.fields.clear();
            summary.hands_on_this = false;
        }
        for (home, function, index) in std::mem::take(&mut summary.calls) {
            if (home, function) != to {
                summary.calls.insert((home, function, index));
            } else if given.iter().take(index + 1).any(|item| item.spread) {
                summary.is_unread = true;
            } else if let Some(item) = given.get(index) {
                self.run(module, item, true, found);
            }
        }
        found.grow(summary);
    }

    /// What a call of a function does, without what it does only to its own variables and new objects.
    pub(super) fn summary(&self, module: usize, function: FunctionId) -> Effects {
        self.effects.answer(self, (module, function), || {
            let code = self.world.module(module);
            let function_code = code.function(function);
            let node = function_code.node;
            let mut found = self.region(module, node);
            found.waits |= function_code.waits;
            found.yields |= function_code.yields;
            found
                .writes
                .retain(|root| !matches!(root, Root::Made(home, made) if *home == module && code.holds(node, *made)));
            let own = |(home, symbol): &(usize, Symbol)| *home == module && code.declares(node, *symbol);
            found.assigns.retain(|symbol| !own(symbol));
            found.reads.retain(|symbol| !own(symbol));
            found
        })
    }
}
