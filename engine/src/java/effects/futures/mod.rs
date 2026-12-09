//! `futures/AsyncBlocking.java`: `AsyncMethodDoesBlockingWork`, a method that returns a future but does its
//! database or remote work before it returns, wrapping the result in a completed future; and `WaitOnAsyncTwin`, a
//! wait on the future of an `...Async` method whose blocking twin the type also has.
use crate::java::bytecode::annotations::Annotation;
use crate::java::bytecode::code::opcodes::{ARETURN, CHECKCAST};
use crate::java::bytecode::descriptor::{self, object_name};
use crate::java::bytecode::pool::Member;
use crate::java::effects::classes::annotations::{Annotated, find};
use crate::java::effects::classes::index::ACC_PUBLIC;
use crate::java::effects::flow::method::{MethodFlow, Sources};
use crate::java::effects::flow::origins::Origins;
use crate::java::effects::flow::program::Program;
use crate::java::effects::kinds::summaries::{self, Call, Summaries};
use crate::java::effects::kinds::table::{DATABASE, REMOTE};
use crate::java::effects::report::Report;
use std::rc::Rc;
use std::sync::Arc;

pub const COMPLETED: &str = "AsyncMethodDoesBlockingWork";
pub const TWIN: &str = "WaitOnAsyncTwin";
const ASYNC: &str = "Lorg/springframework/scheduling/annotation/Async;";
const FUTURES: &[&str] =
    &["java/util/concurrent/Future", "java/util/concurrent/CompletionStage", "kotlinx/coroutines/Deferred"];
const COMPLETED_CALLS: &[(&str, &[&str])] = &[
    ("com/google/common/util/concurrent/Futures", &["immediateFuture"]),
    ("java/util/concurrent/CompletableFuture", &["completedFuture", "completedStage"]),
    ("kotlinx/coroutines/CompletableDeferredKt", &["CompletableDeferred"]),
];
const WAITS: &[&str] = &["get", "join"];
const STATIC_WAITS: &[(&str, &[&str])] = &[
    ("com/google/common/util/concurrent/Futures", &["getUnchecked", "getDone"]),
    ("com/google/common/util/concurrent/Uninterruptibles", &["getUninterruptibly"]),
];
const ASYNC_RESULTS: &[&str] = &[
    "reactor/core/publisher/Mono",
    "reactor/core/publisher/Flux",
    "org/reactivestreams/Publisher",
    "java/util/concurrent/Future",
    "java/util/concurrent/CompletionStage",
    "kotlinx/coroutines/Deferred",
];

struct AsyncBlocking<'a> {
    program: &'a Program,
    summaries: &'a Summaries,
    report: &'a mut Report,
}

fn listed(table: &[(&str, &[&str])], call: &Member) -> bool {
    table.iter().any(|(owner, names)| **owner == *call.owner && names.contains(&&*call.name))
}

pub fn run(program: &Program, summaries: &Summaries, report: &mut Report) {
    let mut rule = AsyncBlocking { program, summaries, report };
    for flow in program.entries() {
        if !flow.analyzed() {
            continue;
        }
        if rule.returns_future(&flow) && !rule.is_async(&flow) {
            rule.completed(&flow);
        }
        rule.twin(&flow);
    }
}

impl AsyncBlocking<'_> {
    fn returns_future(&self, flow: &MethodFlow) -> bool {
        object_name(descriptor::returns(&flow.def().desc))
            .is_some_and(|kind| self.program.index.is_subtype_of_any(kind, FUTURES))
    }

    fn is_async(&self, flow: &MethodFlow) -> bool {
        let (method, class) = (flow.def(), &flow.owner.class);
        let visible = method.access & ACC_PUBLIC != 0;
        if self.marked(&method.visible_annotations, &method.invisible_annotations, 0)
            || (visible && self.marked(&class.visible_annotations, &class.invisible_annotations, 0))
        {
            return true;
        }
        for kind in &self.program.index.ancestors(flow.owner_name()).order {
            let Some(header) = self.program.index.library(kind) else { continue };
            let Some(node) = header.class() else { continue };
            let same =
                |other: &&crate::java::bytecode::class::Method| other.name == method.name && other.desc == method.desc;
            if node.methods.iter().filter(same).any(|other| self.marked(other.visible(), other.invisible(), 0)) {
                return true;
            }
        }
        false
    }

    /// Whether the annotations hold `@Async`, or an annotation that has it, three levels deep.
    fn marked(&self, visible: &[Annotation], invisible: &[Annotation], depth: usize) -> bool {
        if find(ASYNC, visible, invisible).is_some() {
            return true;
        }
        for annotation in visible.iter().chain(invisible) {
            if depth >= 3 {
                continue;
            }
            let kind = object_name(&annotation.desc).unwrap_or(&annotation.desc);
            let Some(header) = self.program.index.library(kind) else { continue };
            let Some(class) = header.class() else { continue };
            if self.marked(&class.visible_annotations, &class.invisible_annotations, depth + 1) {
                return true;
            }
        }
        false
    }

    fn completed(&mut self, flow: &Rc<MethodFlow>) {
        let origins = Origins::new(flow);
        for index in 0..flow.len() {
            if !flow.is(index, ARETURN) {
                continue;
            }
            let returned = flow.operands(index).first().copied();
            for source in origins.identity(returned).terminals.items() {
                let source = *source as usize;
                let Some(call) = flow.call(source).filter(|call| self.completed_call(call)) else { continue };
                let Some(blocking) = self.blocking(flow, &origins, source) else { continue };
                let path = self.path(&blocking);
                let detail = format!("{}|{}", flow.name, path.join(">"));
                let extra = vec![
                    ("wrapper", summaries::label(&call.owner, &call.name, &call.desc).into()),
                    ("path", path.into()),
                ];
                self.report.add(COMPLETED, flow, source, detail, extra);
            }
        }
    }

    fn completed_call(&self, call: &Member) -> bool {
        listed(COMPLETED_CALLS, call) && descriptor::argument_count(&call.desc) == 1
    }

    /// The first database or remote call the wrapped value depends on.
    fn blocking(&self, flow: &Rc<MethodFlow>, origins: &Origins<'_>, wrapper: usize) -> Option<Call> {
        let mut found = None;
        origins.depends_on(flow.argument(wrapper, 0), |at| {
            if found.is_none() {
                if let Some(call) = flow.call(at).filter(|call| self.blocking_kind(flow, at, call)) {
                    found = Some(Call { flow: flow.clone(), index: at, target: call.clone() });
                }
            }
            false
        });
        found
    }

    fn blocking_kind(&self, flow: &Rc<MethodFlow>, at: usize, call: &Arc<Member>) -> bool {
        let result = object_name(descriptor::returns(&call.desc));
        let waits = result.is_some_and(|kind| self.program.index.is_subtype_of_any(kind, ASYNC_RESULTS));
        if waits || (*call.owner == *flow.owner_name() && self.program.anonymous(&call.owner)) {
            return false;
        }
        let kinds = self.summaries.at(self.program, &Call { flow: flow.clone(), index: at, target: call.clone() });
        kinds.contains(DATABASE) || kinds.contains(REMOTE)
    }

    fn path(&self, call: &Call) -> Vec<String> {
        let kinds = self.summaries.at(self.program, call);
        let path = kinds.get(DATABASE).or_else(|| kinds.get(REMOTE));
        path.map(|path| (**path).clone()).unwrap_or_default()
    }

    fn twin(&mut self, flow: &MethodFlow) {
        for index in 0..flow.len() {
            let Some(wait) = flow.call(index).filter(|call| self.waits(call)) else { continue };
            let waited = if ["getUnchecked", "getDone", "getUninterruptibly"].contains(&&*wait.name) {
                flow.argument(index, 0)
            } else {
                flow.receiver(index)
            };
            let Some(call) = direct(flow, waited).filter(|call| call.name.ends_with("Async")) else { continue };
            let Some(sync) = self.synchronous(call) else { continue };
            let simple = &call.owner[call.owner.rfind('/').map_or(0, |slash| slash + 1)..];
            let detail = format!("{}|{}.{}", flow.name, call.owner, call.name);
            let extra = vec![("async", format!("{simple}.{}()", call.name).into()), ("sync", sync.into())];
            self.report.add(TWIN, flow, index, detail, extra);
        }
    }

    fn waits(&self, call: &Member) -> bool {
        let no_arguments = descriptor::argument_count(&call.desc) == 0;
        let instance =
            WAITS.contains(&&*call.name) && self.program.index.is_subtype_of_any(&call.owner, FUTURES) && no_arguments;
        instance || (listed(STATIC_WAITS, call) && descriptor::argument_count(&call.desc) == 1)
    }

    /// `AsyncBlocking.synchronous`: the blocking twin's name, when the type declares one with the same parameters.
    fn synchronous(&self, call: &Member) -> Option<String> {
        let base = call.name.strip_suffix("Async")?;
        let parameters = descriptor::parameters(&call.desc);
        (!base.is_empty() && self.declares(&call.owner, base, parameters, 0)).then(|| format!("{base}()"))
    }

    fn declares(&self, kind: &str, name: &str, parameters: &str, depth: usize) -> bool {
        let Some(header) = self.program.index.library(kind) else { return false };
        let Some(node) = header.class() else { return false };
        if depth > 8 {
            return false;
        }
        if node.methods.iter().any(|method| &*method.name == name && method.desc.starts_with(parameters)) {
            return true;
        }
        let parents = node.super_name.iter().chain(&node.interfaces);
        parents.into_iter().any(|parent| self.declares(parent, name, parameters, depth + 1))
    }
}

/// The call that gives a value directly, through casts; `None` when the value has another producer or several.
fn direct<'f>(flow: &'f MethodFlow, value: Option<Sources<'_>>) -> Option<&'f Arc<Member>> {
    let [insn] = value? else { return None };
    let at = *insn as usize;
    if flow.is(at, CHECKCAST) {
        let operand = if flow.reached(at) { flow.operands(at).first().copied() } else { None };
        return direct(flow, operand);
    }
    flow.call(at)
}
