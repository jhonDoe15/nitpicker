//! `AsyncReadBeforeCommit` (#4975): a transaction saves a new row and then starts work on another thread that looks
//! the row up by its id. The other thread has its own transaction, so it can look before the commit and not find it.
//!
//! Reported only when the code shows all of it: the save and the start are in one method (or one callback) that runs
//! inside a transaction that writes, the object is made there, its id is new, and the id or the object reaches a
//! lookup of the same entity. Work registered for after the commit runs in a method of its own, so it is not seen
//! here; a method that asks whether a transaction is active decides itself when to start the work.
mod executors;
mod lookups;
mod makes;
mod rows;
mod values;

use super::super::races::repositories::Repositories;
use super::super::report::Report;
use super::super::scopes::{self, Scopes};
use super::super::starts::{Direct, Start};
use crate::java::bytecode::descriptor;
use crate::java::effects::flow::method::MethodFlow;
use crate::java::effects::flow::program::{self, Program};
use crate::java::effects::flow::reach;
use crate::java::effects::kinds::summaries::{self, Summaries};
use crate::java::effects::kinds::targets::Call;
use executors::Executors;
use lookups::{Path, Search};
use std::cell::OnceCell;
use std::collections::HashSet;
use std::rc::Rc;
use values::{Bound, Tracer};

pub const RULE: &str = "AsyncReadBeforeCommit";
const SYNCHRONIZATIONS: &str = "org/springframework/transaction/support/TransactionSynchronizationManager";
const ASKS: &[&str] = &["isSynchronizationActive", "isActualTransactionActive"];

struct Rule<'a> {
    program: &'a Program,
    kinds: &'a Summaries,
    repositories: Repositories<'a>,
    direct: OnceCell<Direct>,
    executors: OnceCell<Executors<'a>>,
}

pub fn run(program: &Program, kinds: &Summaries, held: &Scopes<'_>, report: &mut Report) {
    let repositories = Repositories::new(program);
    let rule = Rule {
        program,
        kinds,
        repositories,
        direct: OnceCell::new(),
        executors: OnceCell::new(),
    };
    let mut seen = HashSet::new();
    for scope in held.transactions().into_iter().filter(Scopes::writes) {
        let sites = held.sites(&scope);
        for save in sites.iter().filter(|site| rows::saves(program, site)) {
            if seen.insert((save.flow.id, save.index)) {
                rule.check(&scope.label, save, &sites, report);
            }
        }
    }
}

/// Whether the method asks if a transaction is active, to start the work now or after the commit.
fn decides(flow: &MethodFlow) -> bool {
    let asks = |at: usize| {
        flow.call(at)
            .is_some_and(|call| &*call.owner == SYNCHRONIZATIONS && ASKS.contains(&&*call.name))
    };
    (0..flow.len()).any(asks)
}

impl Rule<'_> {
    fn check(&self, scope: &str, save: &Call, sites: &[Call], report: &mut Report) {
        let flow = &save.flow;
        if !flow.analyzed() || decides(flow) {
            return;
        }
        let started = self.started_after(save, sites);
        if started.is_empty() {
            return;
        }
        let Some(row) = rows::added(self.program, &self.repositories, save) else {
            return;
        };
        let entity = scopes::simple(&row.entity);
        let maybe = row.maybe;
        let tracer = Tracer::of(self.program, row);
        let executors = self.executors.get_or_init(|| Executors::new(self.program));
        for (site, starts) in started {
            if maybe && !reach::always(flow, save.index, site.index) {
                continue;
            }
            let mut known = starts.iter().filter(|start| !executors.deferred(site, start));
            let Some(lookup) = known.find_map(|start| self.lookup(&tracer, site, start)) else {
                continue;
            };
            let label = |call: &Call| summaries::label(&call.target.owner, &call.target.name, &call.target.desc);
            let path: Vec<String> = std::iter::once(label(site)).chain(lookup).collect();
            let detail = format!("{}|{scope}|{}", flow.name(), path.join(">"));
            let extra = vec![
                ("scope", scope.into()),
                ("entity", entity.clone().into()),
                ("write", label(save).into()),
                ("path", path.into()),
            ];
            report.add(RULE, flow, site.index, detail, extra);
        }
    }

    /// The calls that can run after the save, in the same turn of a loop, and start work elsewhere.
    fn started_after<'s>(&self, save: &Call, sites: &'s [Call]) -> Vec<(&'s Call, Vec<Start>)> {
        let flow = &save.flow;
        let turns = self.program.loops(flow);
        let (after, now) = (
            reach::after(flow, save.index, false),
            reach::after(flow, save.index, true),
        );
        let round = |at: usize| turns.iter().any(|turn| turn.contains(save.index) && turn.contains(at));
        let after = |at: usize| if round(at) { now[at] } else { after[at] };
        let direct = || self.direct.get_or_init(|| Direct::new(self.program));
        sites
            .iter()
            .filter(|site| site.flow.id == flow.id && after(site.index) && flow.call(site.index).is_some())
            .map(|site| (site, direct().of(self.program, site)))
            .filter(|(_, starts)| !starts.is_empty())
            .collect()
    }

    fn lookup(&self, tracer: &Tracer<'_>, site: &Call, start: &Start) -> Option<Path> {
        let home = Bound::plain(&site.flow);
        let search = Search::new(tracer, &self.repositories, self.kinds);

        self.task(tracer, &home, site, start)
            .iter()
            .find_map(|task| search.find(task))
    }

    /// The method that runs apart, with what is known of its parameters or of what it captured.
    fn task(&self, tracer: &Tracer<'_>, home: &Bound, site: &Call, start: &Start) -> Vec<Bound> {
        let flow = &site.flow;
        let named = |body: &Rc<MethodFlow>| program::key(body.owner_name(), &body.def().name, &body.def().desc);
        if start.via == "async" || start.via == "listener" {
            let Some(body) = self.program.flow_by_key(&start.task) else {
                return Vec::new();
            };
            let count = descriptor::argument_count(&body.def().desc);
            let given = |position| {
                let value = tracer.value(home, flow.argument(site.index, position), 1)?;
                Some((body.parameter_slot(position), value))
            };
            let slots = (0..count).filter_map(given).collect();
            return vec![Bound { flow: body, slots }];
        }
        let made = self.program.lambdas(flow);
        let runs = made
            .iter()
            .find(|made| made.bodies.iter().any(|body| named(body) == start.task));
        if let Some(made) = runs {
            return lookups::captured(tracer, home, made);
        }
        let object = tracer.value(home, flow.argument(site.index, 0), 1);
        let body = self.program.flow_by_key(&start.task);
        object
            .zip(body)
            .map(|(object, flow)| Bound {
                flow,
                slots: vec![(0, object)],
            })
            .into_iter()
            .collect()
    }
}
