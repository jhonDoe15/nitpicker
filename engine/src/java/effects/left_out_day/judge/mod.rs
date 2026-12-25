mod days;
mod measured;
mod names;
mod refused;
mod walked;

use super::eval::Eval;
use super::exprs::rewrite::Rewrite;
use super::exprs::{Expr, Id, Place, UNKNOWN};
use super::queries::Range;
use crate::java::effects::flow::method::MethodFlow;
use days::Days;
use refused::Refusals;
use rustc_hash::FxHashSet;
use std::collections::BTreeMap;
use std::rc::Rc;

const MOST_STATES: usize = 600;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Reason {
    Picked,
    LastDay,
    SameDay,
}

impl Reason {
    pub fn text(self) -> &'static str {
        match self {
            Reason::Picked => "picked",
            Reason::LastDay => "lastDay",
            Reason::SameDay => "sameDay",
        }
    }
}

pub struct Found {
    pub place: Place,
    pub reason: Reason,
    ends: Vec<(usize, Id)>,
}

#[derive(Clone)]
struct State {
    flow: Rc<MethodFlow>,
    at: usize,
    start: Id,
    end: Id,
}

#[derive(Default)]
struct Verdict {
    reason: Option<Reason>,
    refused: bool,
}

pub struct Judge<'a> {
    eval: &'a Eval<'a>,
    days: Days<'a>,
    refusals: Refusals<'a>,
    begins: FxHashSet<(usize, Id)>,
}

impl<'a> Judge<'a> {
    pub fn new(eval: &'a Eval<'a>, shared: bool) -> Judge<'a> {
        let days = Days::new(eval, shared);
        Judge {
            eval,
            days,
            refusals: Refusals { eval },
            begins: FxHashSet::default(),
        }
    }

    fn states(&self, range: &Range) -> Option<Vec<(State, bool)>> {
        let exprs = &self.eval.exprs;
        let first = State {
            flow: range.flow.clone(),
            at: range.index,
            start: range.start,
            end: range.end,
        };
        let mut seen = FxHashSet::default();
        let (mut open, mut found) = (vec![first], Vec::new());
        while let Some(state) = open.pop() {
            if !seen.insert((state.flow.id, state.at, state.start, state.end)) {
                continue;
            }
            if seen.len() > MOST_STATES {
                return None;
            }
            let given = exprs.has_parameters(state.start) || exprs.has_parameters(state.end);
            let callers = if given { self.eval.callers(&state.flow) } else { &[] };
            for caller in callers {
                let slots = self.eval.given_by(caller, &state.flow);
                let with = Rewrite {
                    slots: &slots,
                    call: None,
                };
                let (start, end) = (exprs.rewrite(state.start, &with), exprs.rewrite(state.end, &with));
                open.push(State {
                    flow: caller.flow.clone(),
                    at: caller.index,
                    start,
                    end,
                });
            }
            let done = callers.is_empty() || self.eval.is_entry(&state.flow);
            found.push((state, done));
        }
        Some(found)
    }

    pub fn judge(&mut self, range: &Range) -> Vec<Found> {
        self.days.begin();
        let exprs = &self.eval.exprs;
        let Some(states) = self.states(range) else {
            return Vec::new();
        };
        let mut places: BTreeMap<Place, Verdict> = BTreeMap::new();
        let mut ends = Vec::new();
        for (state, done) in &states {
            let (starts, lasts) = (exprs.days(state.start), exprs.days(state.end));
            self.begins.extend(
                starts
                    .iter()
                    .filter(|day| !lasts.contains(day))
                    .map(|day| (state.flow.id, *day)),
            );
            ends.extend(lasts.iter().map(|day| (state.flow.id, *day)));
            let refused = self.refusals.one_day(&state.flow, state.at, &starts, &lasts)
                || walked::stops_before(self.eval, &state.flow, &lasts);
            if refused || *done {
                self.finish(range, state, refused, &mut places);
            }
        }
        let good = places.into_iter().filter(|(_, verdict)| !verdict.refused);
        good.filter_map(|(place, verdict)| {
            Some(Found {
                place,
                reason: verdict.reason?,
                ends: ends.clone(),
            })
        })
        .collect()
    }

    pub fn is_read_elsewhere(&self, found: &Found) -> bool {
        found.reason != Reason::SameDay && found.ends.iter().any(|end| self.begins.contains(end))
    }

    fn finish(&self, range: &Range, state: &State, refused: bool, places: &mut BTreeMap<Place, Verdict>) {
        let exprs = &self.eval.exprs;
        let ways = exprs.ways(state.end);
        let harmless = |way: &Id| match exprs.get(*way) {
            Expr::Nothing | Expr::Now | Expr::Midnight { .. } => true,
            Expr::Constant(name) => name.ends_with(".MAX"),
            _ => false,
        };
        let unclear = refused || !ways.iter().all(harmless);
        for way in ways {
            let Expr::Midnight { day, place } = exprs.get(way) else {
                continue;
            };
            let reason = if unclear { None } else { self.reason(range, state, day) };
            let verdict = places.entry(place).or_default();
            verdict.refused |= reason.is_none();
            verdict.reason = verdict
                .reason
                .max(reason)
                .filter(|_| reason.is_some())
                .or(verdict.reason);
        }
    }

    fn reason(&self, range: &Range, state: &State, day: Id) -> Option<Reason> {
        let exprs = &self.eval.exprs;
        let starts = exprs.days(state.start);
        if day != UNKNOWN && starts == [day] && exprs.ways(day).len() == 1 && exprs.ways(state.start).len() == 1 {
            return Some(Reason::SameDay);
        }
        let of = self.days.of(&state.flow, day);
        let before_the_next = starts.iter().any(|start| exprs.ends_the_period_from(day, *start));
        if before_the_next || of.last && !of.unclear && !of.picked && !of.today {
            let follows = starts.iter().any(|start| self.days.of(&state.flow, *start).last);
            return (!follows).then_some(Reason::LastDay);
        }
        let start_ways = exprs
            .ways(state.start)
            .into_iter()
            .filter(|way| exprs.get(*way) != Expr::Nothing);
        let computed = start_ways.fold((0, 0), |(all, from), way| {
            (all + 1, from + usize::from(exprs.holds(way, day)))
        });
        let picked =
            of.picked && !of.unclear && range.included && !exprs.holds(state.start, UNKNOWN) && computed.0 > computed.1;
        picked.then_some(Reason::Picked)
    }
}
