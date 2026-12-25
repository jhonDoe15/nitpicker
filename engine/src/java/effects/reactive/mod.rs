//! `reactive/ReactiveLookups.java`: `ReactiveLookupPerElement`, a per-element `Flux` operator over an in-memory
//! source whose function does database or remote I/O for each element.
use crate::java::bytecode::code::opcodes::INVOKESTATIC;
use crate::java::bytecode::descriptor;
use crate::java::bytecode::pool::Member;
use crate::java::effects::flow::lambdas::Use;
use crate::java::effects::flow::method::MethodFlow;
use crate::java::effects::flow::origins::Origins;
use crate::java::effects::flow::program::Program;
use crate::java::effects::flow::walk::{Ctx, Visitor, Walker};
use crate::java::effects::kinds::summaries::{Call, Summaries};
use crate::java::effects::kinds::table::{DATABASE, REMOTE};
use crate::java::effects::report::Report;
use std::rc::Rc;
use std::sync::Arc;

pub const RULE: &str = "ReactiveLookupPerElement";
const FLUX: &str = "reactor/core/publisher/Flux";
const SOURCES: &[&str] = &["fromIterable", "fromStream", "fromArray"];
const PER_ELEMENT: &[&str] = &["map", "flatMap", "flatMapSequential", "concatMap"];
const BATCHING: &[&str] = &[
    "buffer",
    "bufferTimeout",
    "bufferUntil",
    "bufferWhile",
    "window",
    "windowTimeout",
    "windowUntil",
    "windowWhile",
    "groupBy",
    "collectList",
    "collectMap",
];
const DEPTH: usize = 10;

struct Calls(Vec<Call>);

impl Visitor for Calls {
    fn visit(&mut self, flow: &Rc<MethodFlow>, index: usize, call: &Arc<Member>, _ctx: Ctx) {
        self.0.push(Call {
            flow: flow.clone(),
            index,
            target: call.clone(),
        });
    }

    fn reference(&mut self, flow: &Rc<MethodFlow>, index: usize, target: &Arc<Member>, _ctx: Ctx) {
        self.0.push(Call {
            flow: flow.clone(),
            index,
            target: target.clone(),
        });
    }
}

pub fn run(program: &Program, summaries: &Summaries, report: &mut Report) {
    let walker = Walker::new(program, false);
    for flow in program.summarised().iter() {
        if flow.external || !flow.analyzed() {
            continue;
        }
        let origins = Origins::new(flow);
        for lambda in program.lambdas(flow).iter() {
            let consumer = lambda.consumer.or_else(|| adapted(flow, &origins, lambda.index));
            if let Some(consumer) = consumer.filter(|consumer| operator(program, flow, *consumer)) {
                check(program, summaries, &walker, flow, lambda, consumer, report);
            }
        }
    }
}

/// The call that takes a function object through an adapter (`invokedynamic` that wraps it), as Kotlin makes.
fn adapted(flow: &MethodFlow, origins: &Origins, created: usize) -> Option<usize> {
    for adapter in created + 1..flow.len() {
        if flow.dynamic(adapter).is_none() || !takes(flow, origins, adapter, created) {
            continue;
        }
        let taking =
            (adapter + 1..flow.len()).find(|call| flow.call(*call).is_some() && takes(flow, origins, *call, adapter));
        if taking.is_some() {
            return taking;
        }
    }
    None
}

fn takes(flow: &MethodFlow, origins: &Origins, consumer: usize, created: usize) -> bool {
    flow.operands(consumer)
        .into_iter()
        .any(|operand| origins.identity(Some(operand)).terminals.contains(created as u32))
}

fn operator(program: &Program, flow: &MethodFlow, index: usize) -> bool {
    let Some(call) = flow.call(index) else { return false };
    PER_ELEMENT.contains(&&*call.name) && program.index.is_subtype(&call.owner, FLUX) && in_memory(program, flow, index)
}

fn source(call: &Member) -> bool {
    let flux = &*call.owner == FLUX && SOURCES.contains(&&*call.name);
    let kotlin = &*call.name == "toFlux" && call.owner.starts_with("reactor/kotlin/");
    flux || kotlin
}

/// Whether the operator's `Flux` comes, through other `Flux` operators, from an in-memory source.
fn in_memory(program: &Program, flow: &MethodFlow, index: usize) -> bool {
    let origins = Origins::new(flow);
    let mut pending: Vec<u32> = origins.identity(flow.receiver(index)).terminals.items().to_vec();
    for _ in 0..DEPTH {
        if pending.is_empty() {
            break;
        }
        let mut next = Vec::new();
        for at in pending {
            let at = at as usize;
            let Some(call) = flow.call(at).filter(|call| !BATCHING.contains(&&*call.name)) else {
                continue;
            };
            if source(call) {
                return true;
            }
            let instance = !flow.is(at, INVOKESTATIC);
            let result = descriptor::returns(&call.desc)
                .strip_prefix('L')
                .and_then(|rest| rest.strip_suffix(';'));
            let flux = result.is_some_and(|result| program.index.is_subtype(result, FLUX));
            let receiver = flow.receiver(at);
            if instance && flux && program.index.is_subtype(&call.owner, FLUX) && receiver.is_some() {
                next.extend_from_slice(origins.identity(receiver).terminals.items());
            }
        }
        pending = next;
    }
    false
}

fn check(
    program: &Program,
    summaries: &Summaries,
    walker: &Walker,
    flow: &Rc<MethodFlow>,
    lambda: &Use,
    consumer: usize,
    report: &mut Report,
) {
    let mut calls = Calls(Vec::new());
    if let Some(target) = &lambda.reference {
        calls.0.push(Call {
            flow: flow.clone(),
            index: lambda.index,
            target: target.clone(),
        });
    }
    for body in &lambda.bodies {
        walker.walk(body, Ctx::NONE, &mut calls);
    }
    let desc = flow.call(consumer).map_or("", |call| &call.desc);
    let limited = descriptor::arguments(desc).contains(&"I");
    for call in &calls.0 {
        if &*call.target.owner == call.flow.owner_name() && program.anonymous(&call.target.owner) {
            continue;
        }
        let kinds = summaries.at(program, call);
        let kind = [DATABASE, REMOTE].into_iter().find(|kind| kinds.contains(kind));
        let Some(kind) = kind.filter(|kind| !(limited && *kind == REMOTE)) else {
            continue;
        };
        let path: Vec<String> = kinds.get(kind).map(|path| path.to_vec()).unwrap_or_default();
        let detail = format!("{}|{}", flow.name(), path.join(">"));
        let extra = vec![
            ("kind", kind.into()),
            ("limited", limited.into()),
            ("path", path.into()),
        ];
        report.add(RULE, flow, consumer, detail, extra);
        return;
    }
}
