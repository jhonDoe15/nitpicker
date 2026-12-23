//! Work a call starts on another thread: the starts a method makes, itself or through project calls. They are
//! summaries like the kinds of I/O (`kinds::summaries`), so they follow calls, interfaces (the kinds of start every
//! implementation makes) and modules, with the call path to each. A start the code waits for, or whose handle goes
//! where it may be waited for, is marked `waited`; the others may still run when the method returns. A start is left
//! out when it cannot be shown to happen: an `@Async` method called on `this` or on an object the code makes, an
//! executor that runs at once, a function object or method reference that no known runner takes, a call only a
//! `catch` reaches.
//!
//! Known limits: message sends and reactive subscriptions are not starts yet, coroutines are left out, a wait is
//! read from the starting method as a whole, so one on other work also counts, what an `@Async` method itself starts
//! is not listed, and an executor is named by where the code reads it, not by its bean.
mod handles;
mod spring;
mod tasks;

use super::flow::method::MethodFlow;
use super::flow::program::{self, Program};
use super::kinds::imports::Which;
use super::kinds::summaries::{self, Call, Sum, Summaries};
use super::report::Report;
use super::writes::events::Events;
use std::collections::HashSet;
use std::rc::Rc;

/// The development rule whose rows are the starts, on with `--debug effects-starts`.
pub const RULE: &str = "_LeftoverWork";
const BETWEEN: char = '\u{1f}';

/// One piece of work that is started and not waited for.
#[derive(Debug, PartialEq)]
pub struct Start {
    /// `async`, `listener`, `executor`, `stage`, `thread` or `scheduler`.
    pub via: &'static str,
    /// The executor as the code names it: a field, a factory call, an `@Async` qualifier, or empty.
    pub executor: String,
    /// Whether the method asked about hands the caller a handle on the work by returning it.
    pub returned: bool,
    /// Whether the code that starts it, or a caller on the way, waits for it or may.
    pub waited: bool,
    /// The key of the method that runs apart; empty when the code does not show which.
    pub task: String,
}

const VIAS: &[&str] = &["async", "listener", "executor", "stage", "thread", "scheduler"];

impl Start {
    fn new(via: &'static str, executor: String, task: String) -> Start {
        Start { via, executor, returned: false, waited: false, task }
    }

    fn encode(&self) -> String {
        let returned = if self.returned { "returned" } else { "" };
        let waited = if self.waited { "waited" } else { "" };
        [self.via, &self.executor, returned, waited, &self.task].join(&BETWEEN.to_string())
    }

    pub fn decode(kind: &str) -> Option<Start> {
        let mut parts = kind.split(BETWEEN);
        let via = parts.next().and_then(|via| VIAS.iter().find(|known| **known == via))?;
        let executor = parts.next()?.to_string();
        let returned = parts.next()? == "returned";
        let waited = parts.next()? == "waited";
        Some(Start { via, executor, returned, waited, task: parts.next()?.to_string() })
    }
}

/// The summaries of the starts, to be computed like any other.
pub fn summaries(program: &Program) -> Summaries {
    let events = Events::new(program);
    let classify = move |program: &Program, summaries: &Summaries, call: &Call| {
        direct(program, summaries, &events, call)
    };
    Summaries::with(Which::Starts, Box::new(classify)).sparing()
}

fn started(starts: Vec<Start>, label: &str) -> Sum {
    let path = Rc::new(vec![label.to_string()]);
    let mut sum = Sum::default();
    for start in starts {
        let kind = start.encode();
        if !sum.contains(&kind) {
            sum.0.push((kind, path.clone()));
        }
    }
    sum
}

/// What a call starts by itself, or `None` to ask the summaries of its target.
fn direct(program: &Program, summaries: &Summaries, events: &Events, call: &Call) -> Option<Sum> {
    let target = &call.target;
    if !handles::runs(program, &call.flow, call.index) {
        return Some(Sum::default());
    }
    let label = summaries::label(&target.owner, &target.name, &target.desc);
    if Events::publishes(program, call) {
        return Some(spring::published(program, summaries, events, call, &label));
    }
    if let Some(found) = tasks::direct(program, call).or_else(|| spring::detached(program, call)) {
        return Some(started(found, &label));
    }
    through(program, summaries, call, &label)
}

/// What a call to a project method does to the starts it reaches: a caller that waits has waited for them, and one
/// that does not return a handle keeps it to itself. `None` leaves the callee's summary as it is.
fn through(program: &Program, summaries: &Summaries, call: &Call, label: &str) -> Option<Sum> {
    let (flow, at, target) = (&call.flow, call.index, &call.target);
    program.declaration(&target.owner, &target.name, &target.desc)?;
    let inner = summaries.of(program, &target.owner, &target.name, &target.desc);
    let holds = handles::holds(program, flow);
    let handed = inner.0.iter().any(|(kind, _)| Start::decode(kind).is_some_and(|start| start.returned));
    if !holds && !handed {
        return None;
    }
    let (returned, waited) = handles::outcome(program, flow, at, !target.desc.ends_with(")V"));
    let mut sum = Sum::default();
    for (kind, path) in inner.0 {
        let Some(mut start) = Start::decode(&kind) else { continue };
        start.waited |= holds || (start.returned && waited);
        start.returned &= returned;
        let kind = start.encode();
        if !sum.contains(&kind) {
            let full = std::iter::once(label.to_string()).chain(path.iter().cloned()).collect();
            sum.0.push((kind, Rc::new(full)));
        }
    }
    Some(sum)
}

/// What a call of an abstract method starts: the kinds of start every implementation makes, with all of theirs.
pub fn common(implementations: Vec<Sum>) -> Sum {
    let via = |kind: &str| kind.split(BETWEEN).next().unwrap_or("").to_string();
    let everywhere = |kind: &str| {
        implementations.iter().all(|sum| sum.0.iter().any(|(other, _)| via(other) == via(kind)))
    };
    let mut found = Sum::default();
    for (kind, path) in implementations.iter().flat_map(|sum| &sum.0) {
        if everywhere(kind) && !found.contains(kind) {
            found.0.push((kind.clone(), path.clone()));
        }
    }
    found
}

/// One row for each call site of the module's own classes and each start it reaches.
pub fn report(program: &Program, summaries: &Summaries, report: &mut Report) {
    let Some(sites) = program.summary_sites.get() else { return };
    let enabled = spring::async_enabled(program);
    let all = crate::engine::settings::debug_value("effects-starts") == Some("all");
    // A function object's own method is read where it is made, which tells whether it runs there.
    let entry = |flow: &MethodFlow| program::key(flow.owner_name(), &flow.def().name, &flow.def().desc);
    let entries: HashSet<String> = program.entries().iter().map(|flow| entry(flow)).collect();
    for (_, calls, spared) in sites.iter().filter(|(key, ..)| entries.contains(key)) {
        for (call, _) in calls.iter().zip(spared).filter(|(_, spared)| !**spared) {
            for (kind, path) in summaries.at(program, call).0 {
                let Some(start) = Start::decode(&kind).filter(|start| all || !start.waited) else { continue };
                let detail = format!("{}|{}|{}|{}", call.flow.name, start.via, start.task, start.executor);
                let extra = vec![
                    ("via", start.via.into()),
                    ("executor", start.executor.into()),
                    ("returned", start.returned.into()),
                    ("waited", start.waited.into()),
                    ("task", start.task.into()),
                    ("asyncEnabled", enabled.into()),
                    ("path", (*path).clone().into()),
                ];
                report.add(RULE, &call.flow, call.index, detail, extra);
            }
        }
    }
}
