//! Where a value comes from, and by which steps the code got from there to it.
use super::Flow;
use super::parts::Stored;
use crate::typescript::unchanged_search::code::{From, FunctionId, Id, Item, Kind, Literal, Part, Role, Symbol};
use crate::typescript::unchanged_search::world::calls::{Called, runs_for_each};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Origin {
    Parameter(usize, FunctionId, usize),
    This,
    /// A variable of the module.
    Variable(usize, Symbol),
    /// What a call that cannot be read gives.
    Given(usize, Id),
}

/// A member with a name: `item.children`.
pub const NAMED: u8 = 1;
/// Asked for by something else: `links.get(id)`, `needs[name]`, or a list filtered by it.
pub const LOOKED_UP: u8 = 2;
/// One after the other: `for (const child of children)`.
pub const EACH: u8 = 4;
/// Found by going through a list: `items.find(...)`.
pub const FOUND: u8 = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Trail {
    pub origin: Origin,
    pub steps: u8,
}

pub type Trails = BTreeSet<Trail>;

const SAME: &str = " slice sort toSorted reverse toReversed values keys entries flat pop shift at splice with add set ";

fn one(origin: Origin) -> Trails {
    BTreeSet::from([Trail { origin, steps: 0 }])
}

pub fn after(trails: Trails, steps: u8) -> Trails {
    trails
        .into_iter()
        .map(|trail| Trail {
            steps: trail.steps | steps,
            ..trail
        })
        .collect()
}

fn joined(mut first: Trails, second: Trails) -> Trails {
    first.extend(second);
    first
}

impl Flow {
    pub fn trails(&self, module: usize, id: Id) -> Trails {
        self.solved(|| self.trace(module, id))
    }

    fn trace(&self, module: usize, id: Id) -> Trails {
        self.deeper(Trails::new(), || self.step_from(module, id))
    }

    fn item_trails(&self, module: usize, items: &[Item]) -> Trails {
        items.iter().flat_map(|item| self.trace(module, item.value)).collect()
    }

    fn step_from(&self, module: usize, id: Id) -> Trails {
        let code = self.world.module(module);
        match code.kind(id) {
            Kind::Name(symbol) => self.named(module, *symbol),
            Kind::This => one(Origin::This),
            Kind::Member { name, .. } if name == "length" || name == "size" => Trails::new(),
            Kind::Member { object, .. } => after(self.trace(module, *object), NAMED),
            Kind::Index { object, key } => {
                let object = self.trace(module, *object);
                after(object.clone(), self.key_step(module, &object, *key))
            }
            Kind::Array(items) => self.item_trails(module, items),
            Kind::Object(entries) => entries
                .iter()
                .flat_map(|(_, value)| self.trace(module, *value))
                .collect(),
            Kind::Choice { yes, no, .. } => joined(self.trace(module, *yes), self.trace(module, *no)),
            Kind::Logic { left, right, .. } => joined(self.trace(module, *left), self.trace(module, *right)),
            Kind::Assign { value, .. } | Kind::Await(value) => self.trace(module, *value),
            Kind::Sequence(all) => all.last().map_or_else(Trails::new, |last| self.trace(module, *last)),
            Kind::Call { given, .. } => self.call_trails(module, id, given),
            Kind::Global(_) | Kind::Unread(_) => one(Origin::Given(module, id)),
            _ => Trails::new(),
        }
    }

    fn key_step(&self, module: usize, object: &Trails, key: Id) -> u8 {
        if matches!(self.world.module(module).kind(key), Kind::Literal(Literal::Number(_))) {
            return 0;
        }
        let key = self.trace(module, key);
        let own = |trail: &Trail| trail.steps == EACH && object.iter().any(|one| one.origin == trail.origin);
        if key.iter().all(own) { EACH } else { LOOKED_UP }
    }

    fn named(&self, module: usize, symbol: Symbol) -> Trails {
        let code = self.world.module(module);
        let named = &code.symbols[symbol];
        match named.role {
            Role::Function(_) | Role::Class(_) | Role::Enum => return Trails::new(),
            Role::Import(..) => return one(Origin::Variable(module, symbol)),
            Role::Variable if named.is_top => return one(Origin::Variable(module, symbol)),
            Role::Variable => {}
        }
        self.trails.answer(self, (module, symbol), || {
            let mut found = Trails::new();
            for source in &named.sources {
                let whole = match source.from {
                    From::Value(id) => self.trace(module, id),
                    From::Element(list) | From::Key(list) => after(self.trace(module, list), EACH),
                    From::Parameter(function, index) => self.parameter_trails(module, function, index),
                    From::Unknown => Trails::new(),
                };
                let is_named = source.path.iter().any(|part| matches!(part, Part::Named(_)));
                found.extend(after(whole, if is_named { NAMED } else { 0 }));
            }
            for used in &named.uses {
                if let Stored::Values(values) = self.stored(module, *used) {
                    found.extend(values.into_iter().flat_map(|value| self.trace(module, value)));
                }
            }
            found
        })
    }

    fn parameter_trails(&self, module: usize, function: FunctionId, index: usize) -> Trails {
        let own = || one(Origin::Parameter(module, function, index));
        let Some((call, place)) = self.world.handed_to(module, function) else {
            return own();
        };
        let code = self.world.module(module);
        let Kind::Call { given, .. } = code.kind(call) else {
            return own();
        };
        match self.world.called(module, call) {
            Called::Method { object, name } if place == 0 && runs_for_each(&name) => match (name.as_str(), index) {
                ("reduce" | "reduceRight", 0) => {
                    let start = given
                        .get(1)
                        .map_or_else(Trails::new, |start| self.trace(module, start.value));
                    joined(start, self.answer_trails(module, function))
                }
                ("reduce" | "reduceRight", 1) | ("sort" | "toSorted", 0 | 1) | (_, 0) => {
                    after(self.trace(module, object), EACH)
                }
                _ => Trails::new(),
            },
            Called::Global { name, .. } if name == "Array.from" && place == 1 && index == 0 => {
                after(self.trace(module, given[0].value), EACH)
            }
            _ => own(),
        }
    }

    fn answer_trails(&self, module: usize, function: FunctionId) -> Trails {
        self.given_back.answer(self, (module, function), || {
            let answers = self.world.module(module).answers(function);
            answers
                .into_iter()
                .flat_map(|answer| self.trace(module, answer))
                .collect()
        })
    }

    /// The trails of what a function gives back, seen from a call of it.
    fn callback_trails(&self, module: usize, callback: Option<&Item>, element: Trails) -> Trails {
        let Some((home, function)) = callback.and_then(|item| self.callback(module, item.value)) else {
            return element;
        };
        let answer = self.answer_trails(home, function);
        let foreign = |trail: &Trail| matches!(trail.origin, Origin::Parameter(_, of, _) if of == function);
        answer
            .into_iter()
            .flat_map(|trail| {
                if foreign(&trail) {
                    after(element.clone(), trail.steps)
                } else {
                    Trails::from([trail])
                }
            })
            .collect()
    }

    /// Whether a callback compares with something from outside itself, so that a filter looks something up.
    fn asks_for(&self, module: usize, callback: Option<&Item>) -> bool {
        let Some(callback) = callback else { return false };
        let code = self.world.module(module);
        code.within(callback.value).into_iter().any(|id| match code.kind(id) {
            Kind::Name(symbol) => {
                let named = &code.symbols[*symbol];
                !code.declares(callback.value, *symbol) && !named.is_top && named.role == Role::Variable
            }
            _ => false,
        })
    }

    fn call_trails(&self, module: usize, id: Id, given: &[Item]) -> Trails {
        match self.world.called(module, id) {
            Called::Method { object, name } => {
                let list = || self.trace(module, object);
                match name.as_str() {
                    "get" => after(list(), LOOKED_UP),
                    "find" | "findLast" => after(list(), FOUND),
                    "filter" if self.asks_for(module, given.first()) => after(list(), LOOKED_UP),
                    "filter" => list(),
                    "concat" | "union" => joined(list(), self.item_trails(module, given)),
                    "map" | "flatMap" => self.callback_trails(module, given.first(), after(list(), EACH)),
                    "reduce" | "reduceRight" => {
                        let start = given
                            .get(1)
                            .map_or_else(Trails::new, |start| self.trace(module, start.value));
                        joined(start, self.callback_trails(module, given.first(), after(list(), EACH)))
                    }
                    name if SAME.contains(&format!(" {name} ")) => list(),
                    _ => Trails::new(),
                }
            }
            Called::Global { name, .. } => match name.as_str() {
                "Array.from" if given.len() > 1 => {
                    self.callback_trails(module, given.get(1), after(self.trace(module, given[0].value), EACH))
                }
                "Map" | "Set" | "Array" | "Array.from" | "Array.of" | "Object.values" | "Object.keys"
                | "Object.entries" | "Object.fromEntries" | "Object.assign" | "Object.freeze" | "structuredClone" => {
                    self.item_trails(module, given)
                }
                _ => Trails::new(),
            },
            Called::Class { .. } => self.item_trails(module, given),
            Called::Project {
                module: home,
                function,
                receiver,
            } => {
                let answer = self.answer_trails(home, function);
                let from = |trail: Trail| self.seen_from(module, id, (home, function), receiver, trail);
                answer.into_iter().flat_map(from).collect()
            }
            Called::Parameter(..) | Called::Unread => joined(
                one(Origin::Given(module, id)),
                after(self.item_trails(module, given), LOOKED_UP),
            ),
        }
    }

    /// A trail inside a called function, continued to where its caller got the argument.
    pub fn seen_from(
        &self,
        module: usize,
        call: Id,
        to: (usize, FunctionId),
        receiver: Option<Id>,
        trail: Trail,
    ) -> Trails {
        let code = self.world.module(module);
        let Kind::Call { given, .. } = code.kind(call) else {
            return Trails::new();
        };
        let from = match trail.origin {
            Origin::Parameter(home, function, index) if (home, function) == to => {
                match given
                    .get(index)
                    .filter(|_| given.iter().take(index + 1).all(|item| !item.spread))
                {
                    Some(item) => self.trails(module, item.value),
                    None => self.item_trails(
                        module,
                        &given.iter().filter(|item| item.spread).copied().collect::<Vec<_>>(),
                    ),
                }
            }
            Origin::This => receiver.map_or_else(Trails::new, |object| self.trails(module, object)),
            _ => return Trails::from([trail]),
        };
        after(from, trail.steps)
    }
}
