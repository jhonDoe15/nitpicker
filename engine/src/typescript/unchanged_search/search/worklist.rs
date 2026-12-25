//! A loop over a list of places to visit that grows on the way.
use super::{Searches, Target, goes_deeper};
use crate::typescript::unchanged_search::code::{From, Id, Kind, Module, Part, Symbol, Turns};
use crate::typescript::unchanged_search::flow::trace::{LOOKED_UP, NAMED, Origin};
use crate::typescript::unchanged_search::world::calls::{Called, runs_for_each};
use std::collections::BTreeSet;

const TAKES: [&str; 6] = ["pop", "shift", "at", "splice", "values", "keys"];
const KEEPS: [&str; 6] = ["filter", "slice", "sort", "reverse", "toSorted", "toReversed"];

/// What a loop goes through: the variable, and the code that runs on each turn.
struct Visit {
    list: Symbol,
    region: Id,
}

fn is_name(code: &Module, id: Id, symbol: Symbol) -> bool {
    matches!(code.kind(id), Kind::Name(named) if *named == symbol)
}

fn takes_from(code: &Module, used: Id) -> bool {
    let above = code.parent(used);
    match code.kind(above) {
        Kind::Index { object, .. } => *object == used,
        Kind::Member { name, .. } => TAKES.contains(&name.as_str()) || runs_for_each(name),
        Kind::Loop {
            turns: Turns::Of { list, .. },
            ..
        } => *list == used,
        Kind::Array(_) => true,
        _ => false,
    }
}

/// The value is an element of the list itself, so putting it back adds no place.
fn is_own(code: &Module, value: Id, list: Symbol) -> bool {
    let Kind::Name(symbol) = code.kind(value) else {
        return false;
    };
    code.symbols[*symbol].sources.iter().any(|source| {
        let from = match source.from {
            From::Element(id) | From::Key(id) | From::Value(id) => id,
            _ => return false,
        };
        let steps = source.path.iter().any(|part| matches!(part, Part::Named(_)));
        let taken = match code.kind(from) {
            Kind::Name(_) => true,
            Kind::Index { object, .. } => is_name(code, *object, list),
            Kind::Call { callee, .. } => {
                matches!(code.kind(*callee), Kind::Member { object, .. } if is_name(code, *object, list))
            }
            _ => false,
        };
        !steps && taken && code.base(from) == Some(list)
    })
}

impl Searches<'_> {
    fn visits(&self, module: usize, running: &[Id]) -> Vec<Visit> {
        let code = self.flow.world.module(module);
        let mut found = Vec::new();
        for id in running {
            match code.kind(*id) {
                Kind::Loop {
                    turns: Turns::Of { list, .. },
                    ..
                } => {
                    if let Kind::Name(list) = code.kind(*list) {
                        found.push(Visit {
                            list: *list,
                            region: *id,
                        });
                    }
                }
                Kind::Loop {
                    turns: Turns::Test { .. },
                    ..
                } => {
                    let named: BTreeSet<Symbol> = code
                        .run_in(*id)
                        .into_iter()
                        .filter_map(|used| match code.kind(used) {
                            Kind::Name(symbol) if takes_from(&code, used) => Some(*symbol),
                            _ => None,
                        })
                        .collect();
                    let outside = named.into_iter().filter(|symbol| !code.declares(*id, *symbol));
                    found.extend(outside.map(|list| Visit { list, region: *id }));
                }
                Kind::Call { callee, given, .. } => {
                    if let Kind::Member { object, name } = code.kind(*callee)
                        && name == "forEach"
                        && let (Kind::Name(list), Some(first)) = (code.kind(*object), given.first())
                        && matches!(code.kind(first.value), Kind::Function(_))
                    {
                        found.push(Visit {
                            list: *list,
                            region: first.value,
                        });
                    }
                }
                _ => {}
            }
        }
        found
    }

    /// Whether the node runs several times on one turn of the loop around it.
    fn is_repeated(&self, module: usize, id: Id, region: Id) -> bool {
        let code = self.flow.world.module(module);
        code.above(id).take_while(|above| *above != region).any(|above| {
            match code.kind(above) {
            Kind::Loop { .. } => true,
            Kind::Function(function) => self.flow.world.handed_to(module, *function).is_some_and(|(call, _)| {
                matches!(self.flow.world.called(module, call), Called::Method { name, .. } if runs_for_each(&name))
            }),
            _ => false,
        }
        })
    }

    fn grown(&self, module: usize, visit: &Visit) -> BTreeSet<Origin> {
        let code = self.flow.world.module(module);
        let (mut over, mut places, mut many) = (BTreeSet::new(), 0, false);
        for id in self.running(module, visit.region) {
            match code.kind(id) {
                Kind::Call { callee, given, .. } => {
                    let Kind::Member { object, name } = code.kind(*callee) else {
                        continue;
                    };
                    if !is_name(&code, *object, visit.list) {
                        continue;
                    }
                    let added = match name.as_str() {
                        "push" | "unshift" | "add" => &given[..],
                        "set" => &given[..given.len().min(1)],
                        "splice" => given.get(2..).unwrap_or_default(),
                        _ => continue,
                    };
                    for item in added.iter().filter(|item| !is_own(&code, item.value, visit.list)) {
                        let trails = self.flow.trails(module, item.value);
                        let steps = trails
                            .into_iter()
                            .filter(|trail| trail.steps & (NAMED | LOOKED_UP) != 0);
                        let before = over.len();
                        let found: Vec<Origin> = steps.map(|trail| trail.origin).collect();
                        over.extend(found.iter().copied());
                        if !found.is_empty() || over.len() > before {
                            places += 1;
                            many |= item.spread || self.is_repeated(module, id, visit.region);
                        }
                    }
                }
                Kind::Assign { target, value, .. } if is_name(&code, *target, visit.list) => {
                    let mut from = *value;
                    while let Kind::Call { callee, .. } = code.kind(from)
                        && let Kind::Member { object, name } = code.kind(*callee)
                        && KEEPS.contains(&name.as_str())
                    {
                        from = *object;
                    }
                    if is_name(&code, from, visit.list) || !self.is_list(module, visit) {
                        continue;
                    }
                    let trails = self.flow.trails(module, *value);
                    let deeper: Vec<Origin> = trails
                        .iter()
                        .filter(|trail| goes_deeper(trail.steps))
                        .map(|trail| trail.origin)
                        .collect();
                    many |= !deeper.is_empty();
                    over.extend(deeper);
                }
                _ => {}
            }
        }
        if many || places > 1 { over } else { BTreeSet::new() }
    }

    /// The loop goes through all elements of the list, and not only to one of them.
    fn is_list(&self, module: usize, visit: &Visit) -> bool {
        let code = self.flow.world.module(module);
        code.symbols[visit.list]
            .uses
            .iter()
            .filter(|used| code.holds(visit.region, **used))
            .any(|used| match code.kind(code.parent(*used)) {
                Kind::Loop {
                    turns: Turns::Of { list, .. },
                    ..
                } => list == used,
                Kind::Member { name, .. } => runs_for_each(name) && !name.starts_with("find"),
                _ => false,
            })
    }

    pub fn worklists(&self, (module, function): Target) -> BTreeSet<Origin> {
        let code = self.flow.world.module(module);
        let running = self.running(module, code.function(function).node);
        self.visits(module, &running)
            .iter()
            .flat_map(|visit| self.grown(module, visit))
            .collect()
    }
}
