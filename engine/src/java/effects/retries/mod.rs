//! `retries/StaleRetry.java`: `RetryWithStaleObject`, a retry on an optimistic locking conflict that writes the
//! same object again, loaded before the retry, so every attempt fails the same way: in a Reactor retry chain, a
//! retry loop, or a method annotated with `@Retryable`.
mod conflicts;

use crate::java::bytecode::class::ACC_STATIC;
use crate::java::bytecode::code::opcodes::INVOKESTATIC;
use crate::java::bytecode::descriptor;
use crate::java::bytecode::pool::Member;
use crate::java::effects::flow::loops::Loop;
use crate::java::effects::flow::method::MethodFlow;
use crate::java::effects::flow::origins::{Identity, Origins, Seq};
use crate::java::effects::flow::program::Program;
use crate::java::effects::kinds::summaries;
use crate::java::effects::kinds::summaries::Summaries;
use crate::java::effects::kinds::table::{self, DATABASE};
use crate::java::effects::kinds::targets::Call;
use crate::java::effects::report::Report;
use conflicts::Conflicts;
use fancy_regex::Regex;
use std::rc::Rc;
use std::sync::{Arc, LazyLock};

pub const RULE: &str = "RetryWithStaleObject";
const REACTIVE: &[&str] = &["reactor/core/publisher/Mono", "reactor/core/publisher/Flux"];
static WRITE: LazyLock<Regex> =
    LazyLock::new(|| table::whole(r"(save|saveAndFlush|update|create|insert|persist|merge|replace|upsert)(?!All)\w*"));
const VALUES: &[&str] = &["java/", "kotlin/", "javax/", "reactor/"];
const DEPTH: usize = 10;

struct StaleRetry<'a> {
    program: &'a Program,
    conflicts: Conflicts<'a>,
    summaries: &'a Summaries,
    report: &'a mut Report,
}

/// `StaleRetry.entity`: an object type outside the JDK and the languages' own libraries, or `Object`.
fn entity(desc: &str) -> bool {
    let Some(kind) = descriptor::object_name(desc) else {
        return false;
    };
    kind == "java/lang/Object" || !VALUES.iter().any(|prefix| kind.starts_with(prefix))
}

/// The name of the local the object passed through, without a Kotlin `$`.
fn name(flow: &MethodFlow, identity: &Identity, at: usize) -> String {
    let named = identity
        .slots
        .items()
        .iter()
        .find_map(|slot| flow.local_name(*slot, at));
    named.map_or_else(
        || "the object".to_string(),
        |name| name.strip_prefix('$').unwrap_or(name).to_string(),
    )
}

pub fn run(program: &Program, summaries: &Summaries, report: &mut Report) {
    let mut rule = StaleRetry {
        program,
        conflicts: Conflicts::new(program),
        summaries,
        report,
    };
    for flow in program.summarised().iter() {
        if flow.external || !flow.analyzed() {
            continue;
        }
        rule.reactor(flow);
        rule.loops(flow);
    }
    for flow in program.entries().iter() {
        if flow.analyzed() && rule.conflicts.conflicting(flow) {
            rule.annotated(flow);
        }
    }
}

impl StaleRetry<'_> {
    fn reactor(&mut self, flow: &Rc<MethodFlow>) {
        let origins = Origins::new(flow);
        for index in 0..flow.len() {
            let Some(retry) = flow.call(index) else { continue };
            let reactive =
                retry.name.starts_with("retry") && self.program.index.is_subtype_of_any(&retry.owner, REACTIVE);
            if !reactive || !self.conflicts.retries(flow, &origins, retry, index) {
                continue;
            }
            let chain = self.chain(flow, &origins, index);
            for at in chain.items() {
                let at = *at as usize;
                if let Some(call) = flow.call(at) {
                    let fresh = |inside: usize| chain.contains(inside as u32);
                    let mut rows = Vec::new();
                    self.stale(flow, &origins, call, at, &fresh, &|_| false, &mut rows);
                    for (identity, call, at) in rows {
                        self.flag(flow, &identity, &call, at, "Reactor retry");
                    }
                }
            }
            for lambda in self.program.lambdas(flow).iter() {
                if lambda.consumer.is_some_and(|consumer| chain.contains(consumer as u32)) {
                    lambda
                        .bodies
                        .iter()
                        .for_each(|body| self.capturing(body, lambda.captured));
                }
            }
        }
    }

    fn capturing(&mut self, body: &Rc<MethodFlow>, captured: usize) {
        let instance = body.def().access & ACC_STATIC == 0;
        let count = captured.saturating_sub(usize::from(instance));
        let slots: Vec<u32> = (0..count).map(|parameter| body.parameter_slot(parameter)).collect();
        let origins = Origins::new(body);
        for at in 0..body.len() {
            let Some(call) = body.call(at).filter(|call| self.write(body, at, call)) else {
                continue;
            };
            for (position, argument) in descriptor::arguments(&call.desc).iter().enumerate() {
                let identity = origins.identity(body.argument(at, position));
                let captured = identity.parameters.items().iter().any(|slot| slots.contains(slot));
                if entity(argument) && identity.terminals.is_empty() && captured {
                    self.flag(body, &identity, call, at, "Reactor retry");
                }
            }
        }
    }

    fn flag(&mut self, flow: &MethodFlow, identity: &Identity, call: &Member, at: usize, scope: &str) {
        let name = name(flow, identity, at);
        let detail = format!("{}|{scope}|{name}", flow.name());
        let extra = vec![
            ("scope", scope.into()),
            ("object", name.into()),
            ("write", summaries::label(&call.owner, &call.name, &call.desc).into()),
        ];
        self.report.add(RULE, flow, at, detail, extra);
    }

    /// The calls of the publisher chain the retry operator is called on, nearest first.
    fn chain(&self, flow: &MethodFlow, origins: &Origins<'_>, retry: usize) -> Seq {
        let mut found = Seq::default();
        let mut pending: Vec<u32> = origins.identity(flow.receiver(retry)).terminals.items().to_vec();
        for _ in 0..DEPTH {
            if pending.is_empty() {
                break;
            }
            let mut next = Vec::new();
            for at in pending {
                let Some(call) = flow.call(at as usize) else { continue };
                if !found.add(at) {
                    continue;
                }
                let at = at as usize;
                let operator =
                    !flow.is(at, INVOKESTATIC) && self.program.index.is_subtype_of_any(&call.owner, REACTIVE);
                if operator && flow.receiver(at).is_some() {
                    next.extend(origins.identity(flow.receiver(at)).terminals.items());
                }
            }
            pending = next;
        }
        found
    }

    fn write(&self, flow: &Rc<MethodFlow>, at: usize, call: &Arc<Member>) -> bool {
        if !WRITE.is_match(&call.name).unwrap_or(false) {
            return false;
        }
        let site = Call {
            flow: flow.clone(),
            index: at,
            target: call.clone(),
        };
        self.summaries.at(self.program, &site).contains(DATABASE)
    }

    fn loops(&mut self, flow: &Rc<MethodFlow>) {
        let origins = Origins::new(flow);
        for found in self.program.loops(flow).iter() {
            for attempt in &found.attempts {
                if !self.catches(flow, *attempt) {
                    continue;
                }
                for at in attempt.0..attempt.1.min(flow.len()) {
                    let Some(call) = flow.call(at) else { continue };
                    let inside = |index: usize| found.contains(index);
                    let refreshed = |identity: &Identity| Self::refreshes(flow, &origins, found, identity);
                    let mut rows = Vec::new();
                    self.stale(flow, &origins, call, at, &inside, &refreshed, &mut rows);
                    for (identity, call, at) in rows {
                        self.flag(flow, &identity, &call, at, "retry loop");
                    }
                }
            }
        }
    }

    /// `StaleRetry.stale`: the objects a write inside a retry gets that were not made or refreshed inside it. The
    /// rows are handed back, as the tests may borrow the rule.
    #[allow(clippy::too_many_arguments)]
    fn stale(
        &self,
        flow: &Rc<MethodFlow>,
        origins: &Origins<'_>,
        call: &Arc<Member>,
        at: usize,
        fresh: &dyn Fn(usize) -> bool,
        refreshed: &dyn Fn(&Identity) -> bool,
        rows: &mut Vec<(Identity, Arc<Member>, usize)>,
    ) {
        if !self.write(flow, at, call) {
            return;
        }
        for (position, argument) in descriptor::arguments(&call.desc).iter().enumerate() {
            if !entity(argument) {
                continue;
            }
            let identity = origins.identity(flow.argument(at, position));
            let produced = identity
                .terminals
                .items()
                .iter()
                .any(|terminal| fresh(*terminal as usize));
            if !produced && !refreshed(&identity) {
                rows.push((identity, call.clone(), at));
            }
        }
    }

    fn refreshes(flow: &MethodFlow, origins: &Origins<'_>, found: &Loop, object: &Identity) -> bool {
        for at in found.start..=found.end.min(flow.len().saturating_sub(1)) {
            let Some(call) = flow.call(at) else { continue };
            if &*call.name != "refresh" || descriptor::argument_count(&call.desc) == 0 {
                continue;
            }
            let refreshed = origins.identity(flow.argument(at, 0));
            let slots = refreshed.slots.items().iter().any(|slot| object.slots.contains(*slot));
            if slots
                || refreshed
                    .terminals
                    .items()
                    .iter()
                    .any(|terminal| object.terminals.contains(*terminal))
            {
                return true;
            }
        }
        false
    }

    fn catches(&self, flow: &MethodFlow, attempt: (usize, usize)) -> bool {
        let blocks = flow.def().code.as_ref().map_or(&[][..], |code| &code.try_catch);
        blocks.iter().any(|block| {
            let kind = block.kind.as_deref();
            (block.start as usize, block.end as usize) == attempt
                && kind.is_some_and(|kind| self.conflicts.conflict(kind))
        })
    }

    fn annotated(&mut self, flow: &Rc<MethodFlow>) {
        let origins = Origins::new(flow);
        let parameters = descriptor::arguments(&flow.def().desc);
        for at in 0..flow.len() {
            let Some(call) = flow.call(at).filter(|call| self.write(flow, at, call)) else {
                continue;
            };
            for (position, argument) in descriptor::arguments(&call.desc).iter().enumerate() {
                let identity = origins.identity(flow.argument(at, position));
                for (parameter, kind) in parameters.iter().enumerate() {
                    let passed =
                        identity.terminals.is_empty() && identity.parameters.contains(flow.parameter_slot(parameter));
                    if entity(argument) && entity(kind) && passed {
                        self.flag(flow, &identity, call, at, "@Retryable");
                    }
                }
            }
        }
    }
}
