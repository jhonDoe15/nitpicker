//! A loop that climbs from parent to parent and goes through a list to find each one.
use super::{Searches, Target};
use crate::typescript::unchanged_search::code::{From, Id, Kind, Module, Symbol, Turns};
use crate::typescript::unchanged_search::flow::trace::Origin;
use std::collections::{BTreeSet, HashSet};

fn names(code: &Module, region: Id) -> impl Iterator<Item = Symbol> {
    let named: Vec<Symbol> = code
        .within(region)
        .into_iter()
        .filter_map(|id| match code.kind(id) {
            Kind::Name(symbol) => Some(*symbol),
            _ => None,
        })
        .collect();
    named.into_iter()
}

/// Whether a value is made from what a call gave, also through variables of the loop.
fn comes_from(code: &Module, value: Id, call: Id, inside: Id) -> bool {
    let (mut left, mut seen) = (vec![value], HashSet::new());
    while let Some(region) = left.pop() {
        if code.holds(region, call) {
            return true;
        }
        for symbol in names(code, region).filter(|symbol| code.declares(inside, *symbol)) {
            if seen.insert(symbol) {
                left.extend(
                    code.symbols[symbol]
                        .sources
                        .iter()
                        .filter_map(|source| match source.from {
                            From::Value(id) => Some(id),
                            _ => None,
                        }),
                );
            }
        }
    }
    false
}

impl Searches<'_> {
    pub fn climbs(&self, (module, function): Target) -> BTreeSet<Origin> {
        let code = self.flow.world.module(module);
        let mut over = BTreeSet::new();
        for id in self.running(module, code.function(function).node) {
            let Kind::Loop {
                turns: Turns::Test { .. },
                body,
            } = code.kind(id)
            else {
                continue;
            };
            let nodes = code.run_in(id);
            let current: Vec<(Symbol, Id)> = nodes
                .iter()
                .filter_map(|node| match code.kind(*node) {
                    Kind::Assign { target, value, .. } => match code.kind(*target) {
                        Kind::Name(symbol) if !code.declares(*body, *symbol) => Some((*symbol, *value)),
                        _ => None,
                    },
                    _ => None,
                })
                .collect();
            for node in &nodes {
                let Kind::Call { callee, given, .. } = code.kind(*node) else {
                    continue;
                };
                let Kind::Member { object, name } = code.kind(*callee) else {
                    continue;
                };
                let Some(callback) = given
                    .first()
                    .filter(|_| matches!(name.as_str(), "find" | "findLast" | "filter"))
                else {
                    continue;
                };
                let moves = |symbol: &Symbol| {
                    code.declares(*body, *symbol) || current.iter().any(|(moving, _)| moving == symbol)
                };
                let asks =
                    names(&code, callback.value).any(|symbol| !code.declares(callback.value, symbol) && moves(&symbol));
                let stays = names(&code, *object).all(|symbol| !moves(&symbol));
                if asks && stays && current.iter().any(|(_, value)| comes_from(&code, *value, *node, *body)) {
                    over.extend(self.flow.trails(module, *object).into_iter().map(|trail| trail.origin));
                }
            }
        }
        over
    }
}
