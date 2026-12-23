//! Work a call leaves running: the starts a method makes, itself or through project calls, that may not have
//! finished when it returns. They are summaries like the kinds of I/O (`kinds::summaries`), so they follow calls,
//! interfaces (only what every implementation does) and modules, with the call path to each start. A start is left
//! out when it cannot be shown: a method that waits for what it started, an `@Async` method called on `this` or on an
//! object made there, a `SyncTaskExecutor`, `invokeAll`, a function object kept for later, a call only a `catch`
//! reaches.
//!
//! Known limits: message sends and reactive subscriptions are not starts yet, coroutines are left out, a wait is
//! read from the starting method as a whole, and an executor is named by where the code reads it, not by its bean.
mod spring;
mod tasks;

use super::flow::method::MethodFlow;
use super::flow::program::{self, Program};
use super::flow::walk::Walker;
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
    /// The key of the method that runs apart; empty when the code does not show which.
    pub task: String,
}

const VIAS: &[&str] = &["async", "listener", "executor", "stage", "thread", "scheduler"];

impl Start {
    fn new(via: &'static str, executor: String, task: String) -> Start {
        Start { via, executor, returned: false, task }
    }

    fn encode(&self) -> String {
        let returned = if self.returned { "returned" } else { "" };
        [self.via, &self.executor, returned, &self.task].join(&BETWEEN.to_string())
    }

    pub fn decode(kind: &str) -> Option<Start> {
        let mut parts = kind.split(BETWEEN);
        let via = parts.next().and_then(|via| VIAS.iter().find(|known| **known == via))?;
        let executor = parts.next()?.to_string();
        let returned = parts.next()? == "returned";
        Some(Start { via, executor, returned, task: parts.next()?.to_string() })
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
    let label = summaries::label(&target.owner, &target.name, &target.desc);
    let walker = Walker::new(program, false);
    if Events::publishes(program, call) {
        return Some(spring::published(program, summaries, events, call, &label));
    }
    if let Some(found) = tasks::direct(program, &walker, call) {
        return Some(started(found, &label));
    }
    if let Some(found) = spring::detached(program, &walker, call) {
        return Some(started(found, &label));
    }
    tasks::handed_back(program, summaries, &walker, call, &label)
}

/// One row for each call site of the module's own classes and each start it reaches.
pub fn report(program: &Program, summaries: &Summaries, report: &mut Report) {
    let Some(sites) = program.summary_sites.get() else { return };
    let enabled = spring::async_enabled(program);
    // A function object's own method is read where it is made, which tells whether it runs there.
    let entry = |flow: &MethodFlow| program::key(flow.owner_name(), &flow.def().name, &flow.def().desc);
    let entries: HashSet<String> = program.entries().iter().map(|flow| entry(flow)).collect();
    for (_, calls, spared) in sites.iter().filter(|(key, ..)| entries.contains(key)) {
        for (call, _) in calls.iter().zip(spared).filter(|(_, spared)| !**spared) {
            for (kind, path) in summaries.at(program, call).0 {
                let Some(start) = Start::decode(&kind) else { continue };
                let detail = format!("{}|{}|{}|{}", call.flow.name, start.via, start.task, start.executor);
                let extra = vec![
                    ("via", start.via.into()),
                    ("executor", start.executor.into()),
                    ("returned", start.returned.into()),
                    ("task", start.task.into()),
                    ("asyncEnabled", enabled.into()),
                    ("path", (*path).clone().into()),
                ];
                report.add(RULE, &call.flow, call.index, detail, extra);
            }
        }
    }
}
