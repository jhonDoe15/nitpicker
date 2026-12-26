//! `futures/AsyncBlocking.java`: `AsyncMethodDoesBlockingWork`, a method that returns a future but does its
//! database or remote work before it returns, wrapping the result in a completed future; and `WaitOnAsyncTwin`, a
//! wait on the future of an `...Async` method whose blocking twin the type also has. The wait is left alone where
//! the waiting method is that twin, waiting on its own (`this` or `super`) async method, and where the async method
//! fans out: what it returns comes from a join (`allOf`, `allAsList` and the like) over a stream it maps to futures,
//! which no blocking twin does in parallel. The fan-out is read from the body, so it counts only for methods no
//! class can override (`Program::sealed`); a list of futures filled in a loop is not followed.
use crate::java::bytecode::annotations::Annotation;
use crate::java::bytecode::class::ACC_STATIC;
use crate::java::bytecode::code::opcodes::{ARETURN, CHECKCAST, INVOKESPECIAL};
use crate::java::bytecode::descriptor::{self, object_name};
use crate::java::bytecode::pool::Member;
use crate::java::effects::classes::annotations::{Annotated, find};
use crate::java::effects::classes::index::ACC_PUBLIC;
use crate::java::effects::flow::method::{MethodFlow, Sources};
use crate::java::effects::flow::origins::Origins;
use crate::java::effects::flow::program::Program;
use crate::java::effects::kinds::summaries;
use crate::java::effects::kinds::summaries::Summaries;
use crate::java::effects::kinds::table::{DATABASE, REMOTE};
use crate::java::effects::kinds::targets::Call;
use crate::java::effects::report::Report;
use std::rc::Rc;
use std::sync::Arc;

pub const COMPLETED: &str = "AsyncMethodDoesBlockingWork";
pub const TWIN: &str = "WaitOnAsyncTwin";
const ASYNC: &str = "Lorg/springframework/scheduling/annotation/Async;";
const FUTURES: &[&str] = &[
    "java/util/concurrent/Future",
    "java/util/concurrent/CompletionStage",
    "kotlinx/coroutines/Deferred",
];
const COMPLETED_CALLS: &[(&str, &[&str])] = &[
    ("com/google/common/util/concurrent/Futures", &["immediateFuture"]),
    (
        "java/util/concurrent/CompletableFuture",
        &["completedFuture", "completedStage"],
    ),
    ("kotlinx/coroutines/CompletableDeferredKt", &["CompletableDeferred"]),
];
const WAITS: &[&str] = &["get", "join"];
/// The calls that join several futures into one, and the stream steps that make one future per element.
const JOINS: &[&str] = &[
    "allOf",
    "anyOf",
    "allAsList",
    "successfulAsList",
    "whenAllComplete",
    "whenAllSucceed",
];
const MAPS: &[&str] = &["map", "flatMap", "mapToObj"];
const STATIC_WAITS: &[(&str, &[&str])] = &[
    (
        "com/google/common/util/concurrent/Futures",
        &["getUnchecked", "getDone"],
    ),
    (
        "com/google/common/util/concurrent/Uninterruptibles",
        &["getUninterruptibly"],
    ),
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
    table
        .iter()
        .any(|(owner, names)| **owner == *call.owner && names.contains(&&*call.name))
}

pub fn run(program: &Program, summaries: &Summaries, report: &mut Report) {
    let mut rule = AsyncBlocking {
        program,
        summaries,
        report,
    };
    for flow in program.entries().iter() {
        if !flow.analyzed() {
            continue;
        }
        if rule.returns_future(flow) && !rule.is_async(flow) {
            rule.completed(flow);
        }
        rule.twin(flow);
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
            let Some(header) = self.program.index.library(kind) else {
                continue;
            };
            let Some(node) = header.class() else { continue };
            let same =
                |other: &&crate::java::bytecode::class::Method| other.name == method.name && other.desc == method.desc;
            if node
                .methods
                .iter()
                .filter(same)
                .any(|other| self.marked(other.visible(), other.invisible(), 0))
            {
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
            let Some(header) = self.program.index.library(kind) else {
                continue;
            };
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
                let Some(call) = flow.call(source).filter(|call| Self::completed_call(call)) else {
                    continue;
                };
                let Some(blocking) = self.blocking(flow, &origins, source) else {
                    continue;
                };
                let path = self.path(&blocking);
                let detail = format!("{}|{}", flow.name(), path.join(">"));
                let extra = vec![
                    ("wrapper", summaries::label(&call.owner, &call.name, &call.desc).into()),
                    ("path", path.into()),
                ];
                self.report.add(COMPLETED, flow, source, detail, extra);
            }
        }
    }

    fn completed_call(call: &Member) -> bool {
        listed(COMPLETED_CALLS, call) && descriptor::argument_count(&call.desc) == 1
    }

    /// The first database or remote call the wrapped value depends on.
    fn blocking(&self, flow: &Rc<MethodFlow>, origins: &Origins<'_>, wrapper: usize) -> Option<Call> {
        let mut found = None;
        origins.depends_on(flow.argument(wrapper, 0), |at| {
            if found.is_none()
                && let Some(call) = flow.call(at).filter(|call| self.blocking_kind(flow, at, call))
            {
                found = Some(Call {
                    flow: flow.clone(),
                    index: at,
                    target: call.clone(),
                });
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
        let kinds = self.summaries.at(
            self.program,
            &Call {
                flow: flow.clone(),
                index: at,
                target: call.clone(),
            },
        );
        kinds.contains(DATABASE) || kinds.contains(REMOTE)
    }

    fn path(&self, call: &Call) -> Vec<String> {
        let kinds = self.summaries.at(self.program, call);
        let path = kinds.get(DATABASE).or_else(|| kinds.get(REMOTE));
        path.map_or_default(|path| (**path).clone())
    }

    fn twin(&mut self, flow: &MethodFlow) {
        for index in 0..flow.len() {
            let Some(wait) = flow.call(index).filter(|call| self.waits(call)) else {
                continue;
            };
            let waited = if ["getUnchecked", "getDone", "getUninterruptibly"].contains(&&*wait.name) {
                flow.argument(index, 0)
            } else {
                flow.receiver(index)
            };
            let Some(at) = direct_at(flow, waited) else { continue };
            let Some(call) = flow.call(at).filter(|call| call.name.ends_with("Async")) else {
                continue;
            };
            let Some(sync) = self.synchronous(call) else { continue };
            if self.own_twin(flow, at, call) || self.fans_out(call) {
                continue;
            }
            let simple = &call.owner[call.owner.rfind('/').map_or(0, |slash| slash + 1)..];
            let detail = format!("{}|{}.{}", flow.name(), call.owner, call.name);
            let extra = vec![
                ("async", format!("{simple}.{}()", call.name).into()),
                ("sync", sync.into()),
            ];
            self.report.add(TWIN, flow, index, detail, extra);
        }
    }

    /// Whether the waiting method is the blocking twin of the async one: same name less `Async`, same parameters,
    /// on the async method's type, called on `this` and not through `super`. A call on another instance has that
    /// instance's twin to call, and `super`'s twin is another body, so neither would call itself.
    fn own_twin(&self, flow: &MethodFlow, at: usize, call: &Member) -> bool {
        let (method, base) = (flow.def(), call.name.strip_suffix("Async").unwrap_or(&call.name));
        let receiver = Origins::new(flow).identity(flow.receiver(at));
        let instance = method.access & ACC_STATIC == 0;
        let this = instance && receiver.terminals.is_empty() && receiver.parameters.items() == [0];
        let inherited = flow.is(at, INVOKESPECIAL) && *call.owner != *flow.owner_name();
        *method.name == *base
            && this
            && !inherited
            && descriptor::parameters(&method.desc) == descriptor::parameters(&call.desc)
            && self.program.index.is_subtype(flow.owner_name(), &call.owner)
    }

    /// Whether the called method, which no class can override, returns what a join of futures gives, and the join
    /// takes a stream mapped to futures: `allOf(ids.stream().map(this::fetchPartAsync).toArray(...))`.
    fn fans_out(&self, call: &Member) -> bool {
        let declared = self.program.declaration(&call.owner, &call.name, &call.desc);
        let sealed = self.program.sealed(&call.owner, &call.name, &call.desc);
        let Some((declaring, method)) = declared.filter(|_| sealed) else {
            return false;
        };
        let Some(body) = self.program.body(&declaring, method) else {
            return false;
        };
        let origins = Origins::new(&body);
        let mapped = |at: usize| {
            let step = body.call(at);
            step.is_some_and(|step| step.owner.starts_with("java/util/stream/") && MAPS.contains(&&*step.name))
        };
        let joined = |at: usize| {
            body.call(at).is_some_and(|join| JOINS.contains(&&*join.name))
                && body
                    .operands(at)
                    .iter()
                    .any(|operand| origins.depends_on(Some(operand), mapped))
        };
        let returned = |at: usize| {
            body.operands(at)
                .first()
                .is_some_and(|value| origins.depends_on(Some(value), joined))
        };
        (0..body.len()).any(|at| body.is(at, ARETURN) && returned(at))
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
        let Some(header) = self.program.index.library(kind) else {
            return false;
        };
        let Some(node) = header.class() else { return false };
        if depth > 8 {
            return false;
        }
        if node
            .methods
            .iter()
            .any(|method| &*method.name == name && method.desc.starts_with(parameters))
        {
            return true;
        }
        let parents = node.super_name.iter().chain(&node.interfaces);
        parents
            .into_iter()
            .any(|parent| self.declares(parent, name, parameters, depth + 1))
    }
}

/// The node that gives a value directly, through casts; `None` when the value has another producer or several.
fn direct_at(flow: &MethodFlow, value: Option<Sources<'_>>) -> Option<usize> {
    let [insn] = value? else { return None };
    let at = *insn as usize;
    if flow.is(at, CHECKCAST) {
        let operand = if flow.reached(at) {
            flow.operands(at).first().copied()
        } else {
            None
        };
        return direct_at(flow, operand);
    }
    Some(at)
}
