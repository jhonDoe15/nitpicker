//! What is stored in new objects, and what the parameters of a called function stand for.
use super::Flow;
use super::values::{Root, Value};
use crate::typescript::unchanged_search::code::{FunctionId, Id, Item, Kind, Symbol};
use crate::typescript::unchanged_search::world::calls::{Called, fills};

/// What a use of a variable does to the object it holds.
pub enum Stored {
    Values(Vec<Id>),
    /// It is an argument of a call.
    Handed(Id, usize),
}

impl Flow {
    /// The value an argument gives a parameter: what is passed, or the default.
    pub(super) fn argument(&self, module: usize, call: Id, to: (usize, FunctionId), index: usize) -> Value {
        let caller = self.world.module(module);
        let Kind::Call { given, .. } = caller.kind(call) else {
            return Value::outside();
        };
        if given.iter().take(index + 1).any(|item| item.spread) {
            return given.iter().fold(Value::default(), |all, item| {
                let value = self.value_at(module, item.value);
                all.joined(value.clone().part()).joined(value)
            });
        }
        let code = self.world.module(to.0);
        let parameter = code.function(to.1).parameters.get(index);
        if parameter.is_some_and(|parameter| parameter.rest) {
            let rest = given.get(index..).unwrap_or_default();
            return rest.iter().fold(Value::default(), |all, item| {
                all.joined(self.value_at(module, item.value))
            });
        }
        match given.get(index) {
            Some(item) => self.value_at(module, item.value),
            None => parameter
                .and_then(|parameter| parameter.default)
                .map_or_else(Value::default, |default| {
                    let made = self.value_at(to.0, default);
                    let foreign = |root: &Root| !matches!(root, Root::Made(..));
                    if made.all().iter().any(foreign) {
                        Value::outside()
                    } else {
                        Value::whole(Root::Made(module, call))
                    }
                }),
        }
    }

    /// Says what a root of a called function is for its caller. Objects it made itself are new ones of the call.
    pub(super) fn seen_by_caller(
        &self,
        module: usize,
        call: Id,
        to: (usize, FunctionId),
        receiver: Option<Id>,
        root: Root,
    ) -> Value {
        let code = self.world.module(module);
        match root {
            Root::Parameter(home, function, index) if (home, function) == to => self.argument(module, call, to, index),
            Root::Within(home, function, index) if (home, function) == to => {
                self.argument(module, call, to, index).part()
            }
            Root::This | Root::Field(..) => match receiver {
                Some(object) if matches!(code.kind(object), Kind::This) => Value::one(root),
                Some(object) => {
                    let object = self.value_at(module, object);
                    object.clone().joined(object.part())
                }
                None => Value::one(Root::Outside),
            },
            Root::Made(home, node) if home == to.0 => {
                let callee = self.world.module(home);
                let own = callee.holds(callee.function(to.1).node, node);
                Value::one(if own { Root::Made(module, call) } else { root })
            }
            other => Value::one(other),
        }
    }

    pub(super) fn translated(
        &self,
        module: usize,
        call: Id,
        to: (usize, FunctionId),
        receiver: Option<Id>,
        answer: &Value,
    ) -> Value {
        let mut found = Value::default();
        for root in &answer.top {
            found = found.joined(self.seen_by_caller(module, call, to, receiver, *root));
        }
        for root in &answer.inner {
            found
                .inner
                .extend(self.seen_by_caller(module, call, to, receiver, *root).all());
        }
        found
    }

    /// Adds what the code puts into the new object that a variable holds.
    pub(super) fn with_stored(&self, module: usize, symbol: Symbol, mut value: Value) -> Value {
        let code = self.world.module(module);
        for used in &code.symbols[symbol].uses {
            match self.stored(module, *used) {
                Stored::Values(ids) => {
                    let stored = ids.into_iter().flat_map(|id| self.value_at(module, id).all());
                    value.inner.extend(stored);
                }
                Stored::Handed(call, place) if self.may_store(module, call, place) => {
                    value.inner.insert(Root::Outside);
                }
                Stored::Handed(..) => {}
            }
        }
        value
    }

    /// Whether a call may put something into the object it gets.
    fn may_store(&self, module: usize, call: Id, place: usize) -> bool {
        match self.world.called(module, call) {
            Called::Project {
                module: home, function, ..
            } => {
                let mine = Some((home, function, place));
                let summary = self.summary(home, function);
                if summary.is_unread {
                    return true;
                }
                let code = self.world.module(module);
                let Kind::Call { given, .. } = code.kind(call) else {
                    return true;
                };
                let is_plain = |(at, item): (usize, &Item)| at == place || self.world.is_plain(module, item.value);
                let only_plain = summary.reads.is_empty() && given.iter().enumerate().all(is_plain);
                !only_plain && summary.writes.iter().any(|root| root.parameter() == mine)
            }
            Called::Parameter(..) | Called::Unread | Called::Class { .. } => true,
            _ => false,
        }
    }

    /// Whether a use of a variable puts something into the object it holds.
    pub fn fills_at(&self, module: usize, used: Id) -> bool {
        matches!(self.stored(module, used), Stored::Values(values) if !values.is_empty())
    }

    /// What a use of a variable puts into the object it holds.
    pub(super) fn stored(&self, module: usize, used: Id) -> Stored {
        let code = self.world.module(module);
        let all = |items: &[Item]| Stored::Values(items.iter().map(|item| item.value).collect());
        let mut at = used;
        loop {
            let Some(above) = code.above(at).next() else {
                return all(&[]);
            };
            match code.kind(above) {
                Kind::Member { .. } | Kind::Logic { .. } | Kind::Choice { .. } => at = above,
                Kind::Index { object, .. } if *object == at => at = above,
                Kind::Assign { target, value, .. } if *target == at && at != used => {
                    return Stored::Values(vec![*value]);
                }
                Kind::Call { callee, given, .. } if *callee == at => match code.kind(at) {
                    Kind::Member { name, .. } if fills(name) => return all(given),
                    Kind::Member { name, .. } if name == "get" => at = above,
                    _ => return all(&[]),
                },
                Kind::Call { callee, given, .. } => {
                    let assigns = matches!(code.kind(*callee), Kind::Member { name, .. } if name == "assign");
                    let place = given.iter().position(|item| item.value == at);
                    return match place {
                        Some(0) if assigns => all(&given[1..]),
                        Some(place) => Stored::Handed(above, place),
                        None => all(&[]),
                    };
                }
                _ => return all(&[]),
            }
        }
    }
}
