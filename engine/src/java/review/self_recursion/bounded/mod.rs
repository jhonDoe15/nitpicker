//! Leaves out the recursion that a count stops: a whole number that every call of the cycle hands on, some of them
//! larger, and that is compared with a small limit before.
mod counters;
mod counts;
mod guards;

use super::calls::Call;
use super::graph::{self, Edge};
use crate::java::review::source::{At, Frame, Source, Span};

struct Handed<'a> {
    counter: &'a str,
    step: f64,
    stopped: bool,
}

struct Passed<'c, 'a> {
    call: &'c Call,
    handed: Handed<'a>,
}

impl Edge for Passed<'_, '_> {
    fn ends(&self) -> (usize, usize) {
        self.call.ends()
    }
}

fn is_whole_parameter(source: &Source, frame: &Frame, name: &str) -> bool {
    frame.has_param(name)
        && source.find(frame.open + 1, |text| text == name).is_some_and(|at| {
            let kind = source.text(if source.kotlin { at + 2 } else { at - 1 });
            matches!(
                kind,
                "int" | "long" | "short" | "byte" | "Int" | "Long" | "Short" | "Byte"
            )
        })
}

/// The one argument that hands a counter on, with the parameter that takes it.
fn handed_on<'a>(source: &Source<'a>, call: &Call, counter: &str) -> Option<(&'a str, f64)> {
    let open = call.index + 1;
    let target = &source.frames[call.target];
    let arguments = source.split(Span::new(open + 1, source.partner(open)));
    let mut handed = arguments.into_iter().enumerate().filter_map(|(place, argument)| {
        let named = source.kotlin && source.text(argument.from + 1) == "=";
        let value = Span::new(argument.from + if named { 2 } else { 0 }, argument.to);
        let step = counts::step_from(source, value, counter)?;
        let next = if named {
            source.text(argument.from)
        } else {
            target.params.get(place)?.name
        };
        Some((next, step))
    });
    handed.next().filter(|_| handed.next().is_none())
}

fn hand_on<'a>(source: &Source<'a>, call: &Call, counter: &str) -> Option<Handed<'a>> {
    let frame = &source.frames[call.source];
    if !is_whole_parameter(source, frame, counter) || !counters::is_steady(source, frame.body, counter) {
        return None;
    }
    let (next, step) = handed_on(source, call, counter)?;
    Some(Handed {
        counter: next,
        step,
        stopped: guards::stops_at_limit(source, frame.body, call.index, counter),
    })
}

/// Whether every way round the cycle hands a counter on, adds to it and meets its limit.
fn reaches_limit<'a>(source: &Source<'a>, cycle: &[&Call], start: (usize, &'a str)) -> bool {
    let mut counters = vec![start];
    let mut passed: Vec<Passed> = Vec::new();
    let mut next = 0;
    while next < counters.len() {
        let (node, counter) = counters[next];
        for call in cycle.iter().filter(|call| call.source == node) {
            let Some(handed) = hand_on(source, call, counter) else {
                return false;
            };
            match counters.iter().find(|(node, _)| *node == call.target) {
                Some((_, known)) if *known != handed.counter => return false,
                Some(_) => {}
                None => counters.push((call.target, handed.counter)),
            }
            passed.push(Passed { call, handed });
        }
        next += 1;
    }
    let standing: Vec<&Passed> = passed.iter().filter(|passed| passed.handed.step == 0.0).collect();
    let unguarded: Vec<&Passed> = passed.iter().filter(|passed| !passed.handed.stopped).collect();
    !graph::has_cycle(&standing) && !graph::has_cycle(&unguarded)
}

/// The methods that a Kotlin call can start with fewer arguments than they take, so that a count begins again.
fn left_out(source: &Source, index: At) -> Vec<usize> {
    let open = index + 1;
    if source.text(open) != "(" {
        return Vec::new();
    }
    let name = source.text(index);
    let mut named: Vec<usize> = (0..source.frames.len())
        .filter(|frame| source.frames[*frame].name == name)
        .collect();
    if named.is_empty() || named.iter().any(|frame| source.frames[*frame].open == open) {
        return Vec::new();
    }
    let given = source.split(Span::new(open + 1, source.partner(open))).len();
    if named.iter().any(|frame| source.frames[*frame].params.len() == given) {
        return Vec::new();
    }
    named.retain(|frame| source.frames[*frame].params.len() > given);
    named
}

fn starts_again(source: &Source, reached: &[usize]) -> bool {
    source.kotlin
        && reached.iter().any(|member| {
            let body = source.frames[*member].body;
            (body.from..body.to.min(source.len())).any(|index| {
                left_out(source, index)
                    .into_iter()
                    .any(|frame| reached.contains(&frame))
            })
        })
}

fn is_bounded(source: &Source, calls: &[Call], cycle: &[&Call]) -> bool {
    let node = cycle[0].source;
    let params = &source.frames[node].params;
    !starts_again(source, &graph::reachable(node, calls))
        && params
            .iter()
            .any(|param| reaches_limit(source, cycle, (node, param.name)))
}

pub fn without_bounded(source: &Source, calls: Vec<Call>) -> Vec<Call> {
    let mut bounded = vec![false; calls.len()];
    for places in graph::cycles(&calls) {
        let cycle: Vec<&Call> = places.iter().map(|place| &calls[*place]).collect();
        if is_bounded(source, &calls, &cycle) {
            for place in places {
                bounded[place] = true;
            }
        }
    }
    let mut bounded = bounded.into_iter();
    let mut calls = calls;
    calls.retain(|_| !bounded.next().unwrap_or(false));
    calls
}
