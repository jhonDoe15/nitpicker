//! Cycles of calls that count a parameter up and leave at a fixed limit: `recursion/bounded-cycles.mts`.
mod limit;

use super::no_self_recursion::{Edge, reachable_from};
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::{Node, View};
use limit::Limit;
use oxc_semantic::SymbolId;
use std::collections::HashMap;

struct Cycle<'v, 'a> {
    view: &'v View,
    scopes: &'v Scopes<'a, 'v>,
    edges: Vec<Edge>,
}

fn has_cycle(edges: &[Edge]) -> bool {
    edges
        .iter()
        .any(|edge| reachable_from(edge.target, edges).contains(&edge.source))
}

/// The parameter of a function at a position, when it is a plain name that the function never writes.
fn counter_at(scopes: &Scopes, function: Node, index: usize) -> Option<SymbolId> {
    let parameter = function.list("params").into_iter().nth(index).flatten()?;
    let name = if parameter.is("AssignmentPattern") {
        parameter.node("left")?
    } else {
        parameter
    };
    let symbol = name.is("Identifier").then(|| scopes.variable_named(name)).flatten()?;
    let steady = scopes
        .defs(symbol)
        .iter()
        .all(|definition| definition.kind == DefKind::Parameter);
    (steady && !scopes.references(symbol).iter().any(|reference| reference.write)).then_some(symbol)
}

fn arguments_of<'v>(node: Node<'v>) -> Vec<Node<'v>> {
    let call = node
        .parent()
        .filter(|parent| parent.is("CallExpression") && parent.node("callee") == Some(node));
    call.map(|call| {
        call.list("arguments")
            .into_iter()
            .map_while(|argument| argument.filter(|argument| !argument.is("SpreadElement")))
            .collect()
    })
    .unwrap_or_default()
}

impl Cycle<'_, '_> {
    /// The parameter of the target that gets the counter, and by how much it grew.
    fn handed_on(&self, edge: Edge, counter: SymbolId) -> Option<(SymbolId, f64)> {
        let limit = Limit {
            scopes: self.scopes,
            counter,
        };
        let target = self.view.at(edge.target);
        let mut handed = arguments_of(self.view.at(edge.node))
            .into_iter()
            .enumerate()
            .filter_map(|(index, argument)| {
                limit
                    .step_from(argument)
                    .and_then(|step| Some((counter_at(self.scopes, target, index)?, step)))
            });
        let first = handed.next();
        if handed.next().is_some() { None } else { first }
    }

    fn is_bounded_from(&self, start: u32, counter: SymbolId) -> bool {
        let mut counters = HashMap::from([(start, counter)]);
        let mut pending = vec![start];
        let (mut standing, mut unguarded) = (Vec::new(), Vec::new());
        while let Some(source) = pending.pop() {
            let counter = counters[&source];
            for edge in self.edges.iter().filter(|edge| edge.source == source) {
                let Some((next, step)) = self.handed_on(*edge, counter) else {
                    return false;
                };
                match counters.insert(edge.target, next) {
                    Some(known) if known != next => return false,
                    Some(_) => {}
                    None => pending.push(edge.target),
                }
                if step == 0.0 {
                    standing.push(*edge);
                }
                if !(Limit {
                    scopes: self.scopes,
                    counter,
                })
                .stops(self.view.at(edge.node), self.view.at(source))
                {
                    unguarded.push(*edge);
                }
            }
        }
        !has_cycle(&standing) && !has_cycle(&unguarded)
    }

    fn is_bounded(&self) -> bool {
        let start = self.edges[0].source;
        let function = self.view.at(start);
        (0..function.list("params").len()).any(|index| {
            counter_at(self.scopes, function, index).is_some_and(|counter| self.is_bounded_from(start, counter))
        })
    }
}

/// The edges that are left when every cycle that stops at a fixed depth is taken out.
pub fn without_bounded(view: &View, scopes: &Scopes, edges: Vec<Edge>) -> Vec<Edge> {
    let mut cycles: Vec<Vec<Edge>> = Vec::new();
    for edge in &edges {
        if !reachable_from(edge.target, &edges).contains(&edge.source) {
            continue;
        }
        let reached = reachable_from(edge.source, &edges);
        let known = cycles.iter_mut().find(|cycle| {
            let member = cycle[0].source;
            reached.contains(&member) && reachable_from(member, &edges).contains(&edge.source)
        });
        match known {
            Some(cycle) => cycle.push(*edge),
            None => cycles.push(vec![*edge]),
        }
    }
    let bounded: Vec<u32> = cycles
        .into_iter()
        .map(|edges| Cycle { view, scopes, edges })
        .filter(Cycle::is_bounded)
        .flat_map(|cycle| cycle.edges.into_iter().map(|edge| edge.node))
        .collect();
    edges.into_iter().filter(|edge| !bounded.contains(&edge.node)).collect()
}
