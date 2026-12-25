//! Which existing objects a value may be, or may be a part of.
use super::{Flow, Grows};
use crate::typescript::unchanged_search::code::{
    From, FunctionId, Id, Item, Key, Kind, Literal, Part, Role, Source, Symbol,
};
use crate::typescript::unchanged_search::world::calls::{Called, runs_for_each};
use std::collections::BTreeSet;

const PLAIN: &str = " has includes indexOf lastIndexOf findIndex findLastIndex some every join trim trimStart trimEnd \
toFixed toPrecision toString toLowerCase toUpperCase toLocaleLowerCase toLocaleUpperCase toLocaleString \
toLocaleDateString toLocaleTimeString toISOString padStart padEnd repeat replace replaceAll startsWith endsWith \
substr substring charAt charCodeAt codePointAt localeCompare search test normalize getTime valueOf forEach push \
unshift delete clear hasOwnProperty isSubsetOf isSupersetOf isDisjointFrom ";
const PARTS: [&str; 7] = ["get", "find", "findLast", "at", "pop", "shift", "exec"];
const ITSELF: [&str; 6] = ["sort", "reverse", "fill", "copyWithin", "set", "add"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Root {
    /// An object made by the code at a place: a written object or list, or a call that gives back a new one.
    Made(usize, Id),
    Parameter(usize, FunctionId, usize),
    /// A member or element of a parameter, however deep.
    Within(usize, FunctionId, usize),
    This,
    /// A private field of the class itself, by its place, that starts as a new object and is never replaced.
    Field(usize, usize, usize),
    Outside,
}

/// The objects that a value may be, and the ones that new objects in it may hold.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Value {
    pub top: BTreeSet<Root>,
    pub inner: BTreeSet<Root>,
}

impl Root {
    /// The parameter that this is, or is a part of.
    pub fn parameter(&self) -> Option<(usize, FunctionId, usize)> {
        match *self {
            Root::Parameter(module, function, index) | Root::Within(module, function, index) => {
                Some((module, function, index))
            }
            _ => None,
        }
    }
}

impl Value {
    pub fn one(root: Root) -> Value {
        Value {
            top: BTreeSet::from([root]),
            inner: BTreeSet::new(),
        }
    }

    /// A new object that is new in all its parts.
    pub fn whole(root: Root) -> Value {
        Value {
            inner: BTreeSet::from([root]),
            ..Value::one(root)
        }
    }

    pub fn outside() -> Value {
        Value {
            top: BTreeSet::from([Root::Outside]),
            inner: BTreeSet::from([Root::Outside]),
        }
    }

    pub fn joined(mut self, other: Value) -> Value {
        self.grow(other);
        self
    }

    pub fn all(&self) -> BTreeSet<Root> {
        self.top.union(&self.inner).copied().collect()
    }

    /// A member or element of the value.
    pub fn part(self) -> Value {
        let deeper = |root: &Root| match *root {
            Root::Made(..) => None,
            Root::Parameter(module, function, index) => Some(Root::Within(module, function, index)),
            other => Some(other),
        };
        let mut top: BTreeSet<Root> = self.top.iter().filter_map(deeper).collect();
        if self.top.iter().any(|root| matches!(root, Root::Made(..))) {
            top.extend(self.inner.iter().copied());
        }
        if self.top.iter().any(|root| matches!(root, Root::Field(..))) {
            top.insert(Root::Outside);
        }
        Value { top, inner: self.inner }
    }

    fn held_by(self, root: Root) -> Value {
        Value {
            inner: self.all(),
            top: BTreeSet::from([root]),
        }
    }
}

impl Grows for Value {
    fn grow(&mut self, other: Value) {
        self.top.extend(other.top);
        self.inner.extend(other.inner);
    }
}

impl Flow {
    pub fn value(&self, module: usize, id: Id) -> Value {
        self.solved(|| self.value_at(module, id))
    }

    pub fn symbol_value(&self, module: usize, symbol: Symbol) -> Value {
        self.solved(|| self.variable(module, symbol))
    }

    pub(super) fn value_at(&self, module: usize, id: Id) -> Value {
        if self.world.is_plain(module, id) {
            return Value::default();
        }
        self.deeper(Value::outside(), || self.read(module, id))
    }

    fn items(&self, module: usize, items: &[Item]) -> Value {
        items.iter().fold(Value::default(), |all, item| {
            let value = self.value_at(module, item.value);
            all.joined(if item.spread { value.part() } else { value })
        })
    }

    fn read(&self, module: usize, id: Id) -> Value {
        let code = self.world.module(module);
        let made = Root::Made(module, id);
        match code.kind(id) {
            Kind::Name(symbol) => self.variable(module, *symbol),
            Kind::Global(_) | Kind::Unread(_) => Value::outside(),
            Kind::This => Value::one(Root::This),
            Kind::Member { object, name } if !self.world.accessors(module, *object, name).is_empty() => {
                self.value_at(module, *object).part().joined(Value::outside())
            }
            Kind::Member { object, name } => match self.own_field(module, *object, name) {
                Some(field) => Value {
                    top: BTreeSet::from([field]),
                    inner: BTreeSet::from([Root::Outside]),
                },
                None => self.value_at(module, *object).part(),
            },
            Kind::Index { object, .. } => self.value_at(module, *object).part(),
            Kind::Array(items) => self.items(module, items).held_by(made),
            Kind::Object(entries) => {
                let all = entries.iter().fold(Value::default(), |all, (key, value)| {
                    let value = self.value_at(module, *value);
                    all.joined(if matches!(key, Key::Spread) {
                        value.part()
                    } else {
                        value
                    })
                });
                all.held_by(made)
            }
            Kind::Choice { yes, no, .. } => self.value_at(module, *yes).joined(self.value_at(module, *no)),
            Kind::Logic { left, right, .. } => self.value_at(module, *left).joined(self.value_at(module, *right)),
            Kind::Assign { value, .. } => self.value_at(module, *value),
            Kind::Sequence(all) => all
                .last()
                .map_or_else(Value::default, |last| self.value_at(module, *last)),
            Kind::Await(value) => self.value_at(module, *value).joined(Value::outside()),
            Kind::Yield(_) => Value::outside(),
            Kind::Element { .. } | Kind::Literal(Literal::Pattern { .. }) => Value::one(made),
            Kind::Call { given, .. } => self.call_value(module, id, given),
            _ => Value::default(),
        }
    }

    fn variable(&self, module: usize, symbol: Symbol) -> Value {
        let code = self.world.module(module);
        let named = &code.symbols[symbol];
        match named.role {
            Role::Function(_) | Role::Class(_) => return Value::default(),
            Role::Import(..) | Role::Enum => return Value::outside(),
            Role::Variable if named.is_top => return Value::outside(),
            Role::Variable => {}
        }
        self.values.answer(self, (module, symbol), || {
            let from = named
                .sources
                .iter()
                .fold(Value::default(), |all, source| all.joined(self.sourced(module, source)));
            let is_new = from.top.iter().any(|root| matches!(root, Root::Made(..)));
            if is_new {
                self.with_stored(module, symbol, from)
            } else {
                from
            }
        })
    }

    fn sourced(&self, module: usize, source: &Source) -> Value {
        let whole = match source.from {
            From::Value(id) => self.value_at(module, id),
            From::Element(list) => self.value_at(module, list).part(),
            From::Key(_) => return Value::default(),
            From::Parameter(function, index) => self.parameter(module, function, index),
            From::Unknown => return Value::outside(),
        };
        source.path.iter().fold(whole, |whole, part| match part {
            Part::Rest => whole.clone().joined(whole.part()),
            _ => whole.part(),
        })
    }

    fn parameter(&self, module: usize, function: FunctionId, index: usize) -> Value {
        let own = Value::one(Root::Parameter(module, function, index));
        let Some((call, place)) = self.world.handed_to(module, function) else {
            return own;
        };
        let code = self.world.module(module);
        let Kind::Call { given, .. } = code.kind(call) else {
            return own;
        };
        match self.world.called(module, call) {
            Called::Method { object, name } if place == 0 && runs_for_each(&name) => {
                let list = self.value_at(module, object);
                match (name.as_str(), index) {
                    ("reduce" | "reduceRight", 0) => {
                        let start = given
                            .get(1)
                            .map_or_else(|| list.part(), |start| self.value_at(module, start.value));
                        start.joined(self.answer(module, function))
                    }
                    ("reduce" | "reduceRight", 1) | ("sort" | "toSorted", 0 | 1) | (_, 0) => list.part(),
                    (_, 1) if name != "forEach" => Value::default(),
                    _ => list.clone().joined(list.part()),
                }
            }
            Called::Global { name, .. } if name == "Array.from" && place == 1 => {
                if index == 0 {
                    self.value_at(module, given[0].value).part()
                } else {
                    Value::default()
                }
            }
            _ => own,
        }
    }

    pub(super) fn answer(&self, module: usize, function: FunctionId) -> Value {
        self.answers.answer(self, (module, function), || {
            let code = self.world.module(module);
            let function_code = code.function(function);
            if function_code.waits || function_code.yields {
                return Value::outside();
            }
            let answers = code.answers(function);
            answers.into_iter().fold(Value::default(), |all, answer| {
                all.joined(self.value_at(module, answer))
            })
        })
    }

    fn callback_answer(&self, module: usize, callback: Option<&Item>, element: Value) -> Value {
        match callback.map(|callback| self.callback(module, callback.value)) {
            Some(Some((home, function))) => {
                let answer = self.answer(home, function);
                let foreign = |root: &Root| root.parameter().is_some_and(|(_, of, _)| of == function);
                if answer.all().iter().any(foreign) {
                    answer.joined(element)
                } else {
                    answer
                }
            }
            _ => element.joined(Value::outside()),
        }
    }

    fn call_value(&self, module: usize, id: Id, given: &[Item]) -> Value {
        let made = Root::Made(module, id);
        let first = || {
            given
                .first()
                .map_or_else(Value::default, |first| self.value_at(module, first.value))
        };
        match self.world.called(module, id) {
            Called::Method { object, name } => {
                let name = name.as_str();
                if PLAIN.contains(&format!(" {name} ")) {
                    return Value::default();
                }
                let list = self.value_at(module, object);
                match name {
                    name if PARTS.contains(&name) => list.part(),
                    name if ITSELF.contains(&name) => list,
                    "map" | "flatMap" => self.callback_answer(module, given.first(), list.part()).held_by(made),
                    "reduce" | "reduceRight" => {
                        let start = given
                            .get(1)
                            .map_or_else(Value::default, |start| self.value_at(module, start.value));
                        start.joined(self.callback_answer(module, given.first(), list.part()))
                    }
                    "concat" | "union" | "splice" | "with" | "symmetricDifference" => {
                        let others = self.items(module, given);
                        list.part().joined(others.clone()).joined(others.part()).held_by(made)
                    }
                    _ => list.part().held_by(made),
                }
            }
            Called::Global { name, .. } => match name.as_str() {
                "Object.assign" => {
                    let others = self.items(module, given.get(1..).unwrap_or_default()).part();
                    let first = first();
                    Value {
                        inner: first.inner.union(&others.all()).copied().collect(),
                        top: first.top,
                    }
                }
                "Object.freeze" | "Object" => first(),
                "Array.from" if given.len() > 1 => {
                    self.callback_answer(module, given.get(1), first().part()).held_by(made)
                }
                "Object.create" => Value::outside(),
                name if name.starts_with("JSON.") || name == "structuredClone" => Value::whole(made),
                _ => {
                    let first = first();
                    first
                        .clone()
                        .joined(first.part().part())
                        .joined(self.items(module, given).part())
                        .held_by(made)
                }
            },
            Called::Class { module: home, class } => {
                let own = if self.is_self_made(home, class) {
                    Value::whole(made)
                } else {
                    Value::outside()
                };
                Value {
                    inner: own.inner.union(&self.items(module, given).all()).copied().collect(),
                    ..Value::one(made)
                }
            }
            Called::Project {
                module: home,
                function,
                receiver,
            } => {
                let answer = self.answer(home, function);
                self.translated(module, id, (home, function), receiver, &answer)
            }
            Called::Parameter(..) | Called::Unread => Value::outside(),
        }
    }
}
