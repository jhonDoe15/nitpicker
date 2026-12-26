//! Work a call starts on another thread: the starts a method makes, itself or through project calls. They are
//! summaries like the kinds of I/O (`kinds::summaries`), so they follow calls, interfaces (the kinds of start every
//! implementation makes) and modules, with the call path to each. A start the code waits for, or whose handle goes
//! where it may be waited for, is marked `waited`; the others may still run when the method returns. A start is left
//! out when it cannot be shown to happen: an `@Async` method called on `this` or on an object the code makes, an
//! executor that runs at once, a function object or method reference that no known runner takes, a call only a
//! `catch` reaches.
//!
//! A message send is a start when a listener of the module reads its destination. Each start also says which pool
//! runs it and how many threads that has, where the code shows it (`pools`).
//!
//! Known limits: reactive subscriptions are not starts yet, coroutines are left out, a wait is read from the
//! starting method as a whole, so one on other work also counts, what an `@Async` method itself starts is not
//! listed, a destination passed as a parameter, built at run time or written only in a configuration file is not
//! followed, nor are exchange bindings, and a size from configuration is not known.
mod handles;
mod messages;
mod pools;
mod spring;
mod tasks;
mod values;

use crate::java::effects::kinds::targets::Call;
pub(crate) use spring::proxied;

use super::flow::method::MethodFlow;
use super::flow::program::{self, Program};
use super::kinds::imports::Which;
use super::kinds::summaries;
use super::kinds::summaries::{Sum, Summaries};
use super::report::Report;
use super::writes::events::Events;
use messages::Messages;
use pools::{Pool, Pools, Size};
use std::collections::HashSet;
use std::rc::Rc;

/// The development rule whose rows are the starts, on with `--debug effects-starts`.
pub const RULE: &str = "_LeftoverWork";
/// The rows of the starts whose pool has a known number of threads, waited for or not.
pub const BOUNDED: &str = "_BoundedStart";
const BETWEEN: char = '\u{1f}';

/// One piece of work that is started and not waited for.
#[derive(Debug, PartialEq)]
pub struct Start {
    /// `async`, `listener`, `executor`, `stage`, `thread`, `scheduler` or `message`.
    pub via: &'static str,
    /// The executor as the code names it: a field, a factory call, an `@Async` qualifier, a message's destination,
    /// or empty.
    pub executor: String,
    pub pool: Pool,
    /// Whether the method asked about hands the caller a handle on the work by returning it.
    pub returned: bool,
    /// Whether the code that starts it, or a caller on the way, waits for it or may.
    pub waited: bool,
    /// The key of the method that runs apart; empty when the code does not show which.
    pub task: String,
}

const VIAS: &[&str] = &[
    "async",
    "listener",
    "executor",
    "stage",
    "thread",
    "scheduler",
    "message",
];

impl Start {
    fn new(via: &'static str, executor: String, task: String) -> Start {
        let pool = Pool::default();
        Start {
            via,
            executor,
            pool,
            returned: false,
            waited: false,
            task,
        }
    }

    fn encode(&self) -> String {
        let returned = if self.returned { "returned" } else { "" };
        let waited = if self.waited { "waited" } else { "" };
        let size = self.pool.size.text();
        let parts = [
            self.via,
            &self.executor,
            &self.pool.id,
            &size,
            returned,
            waited,
            &self.task,
        ];
        parts.join(&BETWEEN.to_string())
    }

    pub fn decode(kind: &str) -> Option<Start> {
        let mut parts = kind.split(BETWEEN);
        let via = parts.next().and_then(|via| VIAS.iter().find(|known| **known == via))?;
        let executor = parts.next()?.to_string();
        let pool = Pool {
            id: parts.next()?.to_string(),
            size: Size::parse(parts.next()?),
        };
        let returned = parts.next()? == "returned";
        let waited = parts.next()? == "waited";
        Some(Start {
            via,
            executor,
            pool,
            returned,
            waited,
            task: parts.next()?.to_string(),
        })
    }
}

/// The summaries of the starts, to be computed like any other.
pub fn summaries(program: &Program) -> Summaries {
    let known = Known {
        events: Events::new(program),
        messages: Messages::new(program),
        pools: Pools::new(program),
    };
    let classify =
        move |program: &Program, summaries: &Summaries, call: &Call| direct(program, summaries, &known, call);
    Summaries::with(Which::Starts, Box::new(classify)).sparing()
}

/// What the module declares that calls are matched against.
struct Known {
    events: Events,
    messages: Messages,
    pools: Pools,
}

/// The starts single calls make themselves, for a rule that follows what the work is given.
pub struct Direct {
    events: Events,
    pools: Pools,
}

impl Direct {
    pub fn new(program: &Program) -> Direct {
        Direct {
            events: Events::new(program),
            pools: Pools::new(program),
        }
    }

    /// What the call starts at once on another thread. Work of Spring's own proxies counts only when the classes of
    /// the module turn `@Async` on, and a listener that waits for the commit does not count.
    pub fn of(&self, program: &Program, call: &Call) -> Vec<Start> {
        if !handles::runs(program, &call.flow, call.index) {
            return Vec::new();
        }
        if Events::publishes(program, call) {
            return spring::listening(program, &self.pools, &self.events, call);
        }
        let task = tasks::direct(program, &self.pools, call);
        let found = task
            .or_else(|| spring::detached(program, &self.pools, call))
            .unwrap_or_default();
        let enabled = || spring::async_enabled(program);
        if found.iter().any(|start| start.via == "async") && !enabled() {
            Vec::new()
        } else {
            found
        }
    }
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
fn direct(program: &Program, summaries: &Summaries, known: &Known, call: &Call) -> Option<Sum> {
    let target = &call.target;
    if !handles::runs(program, &call.flow, call.index) {
        return Some(Sum::default());
    }
    let label = summaries::label(&target.owner, &target.name, &target.desc);
    if Events::publishes(program, call) {
        return Some(spring::published(program, summaries, known, call, &label));
    }
    if let Some(found) = known.messages.direct(program, call, &label) {
        return Some(found);
    }
    let pools = &known.pools;
    if let Some(found) = tasks::direct(program, pools, call).or_else(|| spring::detached(program, pools, call)) {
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
    let handed = inner
        .0
        .iter()
        .any(|(kind, _)| Start::decode(kind).is_some_and(|start| start.returned));
    if !holds && !handed {
        return None;
    }
    let (returned, waited) = handles::outcome(program, flow, at, !target.desc.ends_with(")V"));
    let mut sum = Sum::default();
    for (kind, path) in inner.0 {
        let Some(mut start) = Start::decode(&kind) else {
            continue;
        };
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
        implementations
            .iter()
            .all(|sum| sum.0.iter().any(|(other, _)| via(other) == via(kind)))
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
    let Some(sites) = program.summary_sites.get() else {
        return;
    };
    let enabled = spring::async_enabled(program);
    let all = crate::engine::settings::debug_value("effects-starts") == Some("all");
    // A function object's own method is read where it is made, which tells whether it runs there.
    let entry = |flow: &MethodFlow| program::key(flow.owner_name(), &flow.def().name, &flow.def().desc);
    let entries: HashSet<String> = program.entries().iter().map(|flow| entry(flow)).collect();
    for (_, calls, spared) in sites.iter().filter(|(key, ..)| entries.contains(key)) {
        for (call, _) in calls.iter().zip(spared).filter(|(_, spared)| !**spared) {
            for (kind, path) in summaries.at(program, call).0 {
                let Some(start) = Start::decode(&kind) else {
                    continue;
                };
                let size = start.pool.size.text();
                let detail = format!(
                    "{}|{}|{}|{}|{size}",
                    call.flow.name(),
                    start.via,
                    start.task,
                    start.executor
                );
                let extra = vec![
                    ("via", start.via.into()),
                    ("executor", start.executor.into()),
                    ("pool", start.pool.id.into()),
                    ("threads", start.pool.size.text().into()),
                    ("returned", start.returned.into()),
                    ("waited", start.waited.into()),
                    ("task", start.task.into()),
                    ("asyncEnabled", enabled.into()),
                    ("path", (*path).clone().into()),
                ];
                if matches!(start.pool.size, Size::Threads(_)) {
                    report.add(BOUNDED, &call.flow, call.index, detail.clone(), extra.clone());
                }
                if all || !start.waited {
                    report.add(RULE, &call.flow, call.index, detail, extra);
                }
            }
        }
    }
}
