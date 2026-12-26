//! Where code runs and what becomes of a handle on started work: the function objects a method really runs, the
//! waits around a call, whether what it gives reaches the caller, and the objects no Spring proxy stands for.
use crate::java::bytecode::code::Operand;
use crate::java::bytecode::code::opcodes::{
    AASTORE, ARETURN, GETFIELD, GETSTATIC, INVOKESTATIC, NEW, PUTFIELD, PUTSTATIC,
};
use crate::java::bytecode::pool::Member;
use crate::java::effects::classes::store::Loaded;
use crate::java::effects::flow::method::{MethodFlow, Sources};
use crate::java::effects::flow::origins::Origins;
use crate::java::effects::flow::program::Program;
use crate::java::effects::flow::walk::Walker;
use std::rc::Rc;
use std::sync::Arc;

pub(super) type Calls = &'static [(&'static str, &'static [&'static str])];

const FUTURES: &[&str] = &["java/util/concurrent/Future", "java/util/concurrent/CompletionStage"];
const SYNCHRONOUS: &str = "org/springframework/core/task/SyncTaskExecutor";
const THREAD: &str = "java/lang/Thread";
/// Calls that take a function object and run it, besides the stream steps and the ones that start work.
const RUNNERS: Calls = &[
    (
        "java/util/Optional",
        &[
            "map",
            "flatMap",
            "ifPresent",
            "ifPresentOrElse",
            "filter",
            "orElseGet",
            "or",
        ],
    ),
    (
        "java/util/Map",
        &["computeIfAbsent", "computeIfPresent", "compute", "merge", "forEach"],
    ),
    (
        "java/util/concurrent/CompletionStage",
        &["thenApply", "thenAccept", "thenRun", "thenCompose", "whenComplete"],
    ),
    (
        "org/springframework/transaction/support/TransactionOperations",
        &["execute", "executeWithoutResult"],
    ),
];
/// Calls that wait for work without holding its future.
const HOLDS: Calls = &[
    ("java/util/concurrent/CountDownLatch", &["await"]),
    ("java/util/concurrent/CyclicBarrier", &["await"]),
    (
        "java/util/concurrent/Phaser",
        &["arriveAndAwaitAdvance", "awaitAdvance"],
    ),
    (
        "java/util/concurrent/ExecutorService",
        &["awaitTermination", "close", "invokeAll"],
    ),
    ("java/util/concurrent/CompletionService", &["take"]),
    ("java/util/concurrent/ForkJoinTask", &["join", "invoke"]),
    (THREAD, &["join"]),
];
/// Calls that wait for a future or a stage; `allOf` and `anyOf` only make another one.
const JOINS: Calls = &[(FUTURES[0], &["get", "resultNow"]), (FUTURES[1], &["join", "get"])];

pub(super) fn listed(program: &Program, table: Calls, call: &Member) -> bool {
    let matches =
        |(kind, names): &(&str, &[&str])| names.contains(&&*call.name) && program.index.is_subtype(&call.owner, kind);
    table.iter().any(matches)
}

/// The method that makes the function object whose body `flow` is, and the call there that takes it.
fn maker(program: &Program, flow: &MethodFlow) -> Option<(Rc<MethodFlow>, Option<usize>)> {
    let name = &*flow.def().name;
    if !name.contains("lambda$") && !program.anonymous(flow.owner_name()) {
        return None;
    }
    let outer = flow.owner.class.outer_class.as_deref().unwrap_or(flow.owner_name());
    let node = program.index.node(outer)?;
    (0..node.class.methods.len())
        .map(|at| program.flow(node, at))
        .filter(|method| method.id != flow.id)
        .find_map(|method| {
            let made = program.lambdas(&method);
            let consumer = made
                .iter()
                .find(|made| made.bodies.iter().any(|body| body.id == flow.id))?
                .consumer;
            Some((method, consumer))
        })
}

/// The method the code is written in and, for a function object's body, those around it.
fn around(program: &Program, flow: &Rc<MethodFlow>) -> Vec<Rc<MethodFlow>> {
    let outer = |inner: &Rc<MethodFlow>| maker(program, inner).map(|(method, _)| method);
    std::iter::successors(Some(flow.clone()), outer).take(8).collect()
}

fn any_call(program: &Program, flow: &Rc<MethodFlow>, table: Calls) -> bool {
    let inside = |method: &Rc<MethodFlow>| {
        (0..method.len()).any(|at| method.call(at).is_some_and(|call| listed(program, table, call)))
    };
    around(program, flow).iter().any(inside)
}

/// Whether the code waits for a future or a stage.
pub(super) fn joins(program: &Program, flow: &Rc<MethodFlow>) -> bool {
    any_call(program, flow, JOINS)
}

/// Whether the code waits on a latch, a pool or a thread.
pub(super) fn holds(program: &Program, flow: &Rc<MethodFlow>) -> bool {
    any_call(program, flow, HOLDS)
}

fn runner(program: &Program, call: &Member) -> bool {
    let walker = Walker::new(program, false);
    let thread = &*call.name == "<init>" && program.index.is_subtype(&call.owner, THREAD);
    thread
        || walker.iterating(call)
        || walker.is_async(call)
        || listed(program, RUNNERS, call)
        || super::tasks::via(program, call).is_some()
}

/// Whether the node at `index` runs what it names: a call does, and a function object or method reference does when
/// the call that takes it is one known to run it. One that is only kept, returned or handed elsewhere may never run.
pub(super) fn runs(program: &Program, flow: &Rc<MethodFlow>, index: usize) -> bool {
    let taken = |method: &MethodFlow, consumer: Option<usize>| {
        consumer
            .and_then(|at| method.call(at))
            .is_some_and(|call| runner(program, call))
    };
    if flow.call(index).is_none() {
        let made = program.lambdas(flow);
        if !taken(
            flow,
            made.iter()
                .find(|made| made.index == index)
                .and_then(|made| made.consumer),
        ) {
            return false;
        }
    }
    let mut body = flow.clone();
    for _ in 0..8 {
        let Some((method, consumer)) = maker(program, &body) else {
            return true;
        };
        if !taken(&method, consumer) {
            return false;
        }
        body = method;
    }
    false
}

fn returns_result(flow: &MethodFlow, at: usize) -> bool {
    let origins = Origins::new(flow);
    let gives = |index: usize| {
        flow.is(index, ARETURN) && origins.depends_on(flow.operands(index).first().copied(), |source| source == at)
    };
    flow.analyzed() && (0..flow.len()).any(gives)
}

/// Whether the method stores what the node gives, or passes it to a call that is not about it.
fn passed_on(program: &Program, flow: &MethodFlow, at: usize) -> bool {
    if !flow.analyzed() {
        return true;
    }
    let origins = Origins::new(flow);
    let from = |value: &[u32]| origins.identity(Some(value)).terminals.contains(at as u32);
    (0..flow.len()).any(|index| {
        if flow.is(index, PUTFIELD) || flow.is(index, PUTSTATIC) {
            return flow.operands(index).last().is_some_and(|value| from(value));
        }
        if flow.is(index, AASTORE) {
            let operands = flow.operands(index);
            let [array, _, value] = operands.as_slice() else {
                return false;
            };
            let leaves = |made: &u32| {
                let made = *made as usize;
                returns_result(flow, made) || passed_on(program, flow, made)
            };
            return from(value) && origins.identity(Some(array)).terminals.items().iter().any(leaves);
        }
        let Some(call) = flow.call(index) else { return false };
        let combines = ["allOf", "anyOf"].contains(&&*call.name) && program.index.is_subtype(&call.owner, FUTURES[1]);
        let receiver = usize::from(!flow.is(index, INVOKESTATIC));
        !combines && flow.operands(index).iter().skip(receiver).any(|value| from(value))
    })
}

/// What becomes of what the node gives: whether it reaches the caller of the method the code is written in, and
/// whether it goes somewhere else, where it may be waited for.
fn fate(program: &Program, flow: &Rc<MethodFlow>, at: usize) -> (bool, bool) {
    let (mut flow, mut at) = (flow.clone(), at);
    for _ in 0..8 {
        if !returns_result(&flow, at) {
            return (false, passed_on(program, &flow, at));
        }
        match maker(program, &flow) {
            None => return (true, false),
            Some((method, Some(consumer))) => (flow, at) = (method, consumer),
            Some(_) => break,
        }
    }
    (false, true)
}

/// The node whose result carries what the call at `index` gives: the call, or for a method reference the call that
/// takes it.
pub(super) fn carrier(program: &Program, flow: &MethodFlow, index: usize) -> Option<usize> {
    if flow.call(index).is_some() {
        return Some(index);
    }
    program
        .lambdas(flow)
        .iter()
        .find(|made| made.index == index)
        .and_then(|made| made.consumer)
}

/// What becomes of the handle a start at `index` gives (`handle` when it gives one): whether the method returns it,
/// and whether the code waits for the work or may.
pub(super) fn outcome(program: &Program, flow: &Rc<MethodFlow>, index: usize, handle: bool) -> (bool, bool) {
    let carrier = carrier(program, flow, index).filter(|_| handle);
    let (returned, passed) = carrier.map_or((false, false), |at| fate(program, flow, at));
    let waited = holds(program, flow) || (handle && (passed || joins(program, flow)));
    (returned, waited)
}

/// Whether a value is made where it shows that work given to it runs at once, or that it is no bean.
fn made(program: &Program, flow: &MethodFlow, at: usize, kind: Made) -> bool {
    let new = match flow.insn(at).map(|insn| &insn.operand) {
        Some(Operand::Type(desc)) if flow.is(at, NEW) => Some(&**desc),
        _ => None,
    };
    match kind {
        Made::Here => new.is_some(),
        Made::Synchronous => {
            let direct = flow.call(at).is_some_and(|call| &*call.name == "directExecutor");
            direct || flow.dynamic(at).is_some() || new.is_some_and(|new| program.index.is_subtype(new, SYNCHRONOUS))
        }
    }
}

#[derive(Clone, Copy)]
pub(super) enum Made {
    Here,
    Synchronous,
}

/// Whether the value is, or is read from a field that its class sets to, something of that kind.
pub(super) fn holds_made(program: &Program, flow: &MethodFlow, value: Option<Sources<'_>>, kind: Made) -> bool {
    let terminals = Origins::new(flow).identity(value).terminals;
    terminals.items().iter().any(|at| {
        let at = *at as usize;
        if made(program, flow, at, kind) {
            return true;
        }
        let read = flow.is(at, GETFIELD) || flow.is(at, GETSTATIC);
        let Some(field) = flow.field(at).filter(|_| read) else {
            return false;
        };
        program
            .index
            .node(&field.owner)
            .is_some_and(|node| sets(program, node, field, kind))
    })
}

fn sets(program: &Program, node: &Arc<Loaded>, field: &Member, kind: Made) -> bool {
    (0..node.class.methods.len())
        .map(|at| program.flow(node, at))
        .filter(|method| method.analyzed())
        .any(|method| {
            let origins = Origins::new(&method);
            (0..method.len()).any(|at| {
                let store = method.is(at, PUTFIELD) || method.is(at, PUTSTATIC);
                let same = method
                    .field(at)
                    .is_some_and(|put| put.owner == field.owner && put.name == field.name);
                let value = method.operands(at).last().copied();
                store
                    && same
                    && origins
                        .identity(value)
                        .terminals
                        .items()
                        .iter()
                        .any(|source| made(program, &method, *source as usize, kind))
            })
        })
}
