//! The starts the JDK and Spring's task types make, and what becomes of the handle a call returns.
use super::Start;
use crate::java::bytecode::code::opcodes::{ARETURN, GETFIELD, GETSTATIC, INVOKESTATIC};
use crate::java::bytecode::descriptor::{self, object_name};
use crate::java::bytecode::pool::Member;
use crate::java::effects::flow::method::{MethodFlow, Sources};
use crate::java::effects::flow::origins::Origins;
use crate::java::effects::flow::program::{self, Program};
use crate::java::effects::flow::walk::Walker;
use crate::java::effects::kinds::summaries::{Call, Sum, Summaries};
use std::rc::Rc;

type Calls = &'static [(&'static str, &'static [&'static str])];

const FUTURES: &[&str] = &["java/util/concurrent/Future", "java/util/concurrent/CompletionStage"];
const EXECUTOR: &str = "java/util/concurrent/Executor";
const SYNCHRONOUS: &str = "org/springframework/core/task/SyncTaskExecutor";
const THREAD: &str = "java/lang/Thread";
const EXECUTORS: Calls = &[(EXECUTOR, &["execute"]), ("java/util/concurrent/ExecutorService", &["submit"])];
const SCHEDULERS: Calls = &[
    ("java/util/concurrent/ScheduledExecutorService", &["schedule", "scheduleAtFixedRate", "scheduleWithFixedDelay"]),
    ("java/util/Timer", &["schedule", "scheduleAtFixedRate"]),
    ("org/springframework/scheduling/TaskScheduler", &["schedule", "scheduleAtFixedRate", "scheduleWithFixedDelay"]),
];
const THREADS: Calls =
    &[(THREAD, &["start", "startVirtualThread"]), ("java/lang/Thread$Builder", &["start"])];
/// Calls that wait for work without holding its future.
const WAITS: Calls = &[
    ("java/util/concurrent/CountDownLatch", &["await"]),
    ("java/util/concurrent/CyclicBarrier", &["await"]),
    ("java/util/concurrent/Phaser", &["arriveAndAwaitAdvance", "awaitAdvance"]),
    ("java/util/concurrent/ExecutorService", &["awaitTermination", "close"]),
    (THREAD, &["join"]),
];

fn listed(program: &Program, table: Calls, call: &Member) -> bool {
    let matches = |(kind, names): &(&str, &[&str])| {
        names.contains(&&*call.name) && program.index.is_subtype(&call.owner, kind)
    };
    table.iter().any(matches)
}

pub fn future(program: &Program, kind: &str) -> bool {
    program.index.is_subtype_of_any(kind, FUTURES)
}

/// The method that makes the function object whose body `flow` is.
fn maker(program: &Program, flow: &MethodFlow) -> Option<Rc<MethodFlow>> {
    let name = &*flow.def().name;
    if !name.contains("lambda$") && !program.anonymous(flow.owner_name()) {
        return None;
    }
    let outer = flow.owner.class.outer_class.as_deref().unwrap_or(flow.owner_name());
    let node = program.index.node(outer)?;
    let own = |body: &Rc<MethodFlow>| body.id == flow.id;
    let makes = |method: &Rc<MethodFlow>| {
        method.id != flow.id && program.lambdas(method).iter().any(|lambda| lambda.bodies.iter().any(own))
    };
    (0..node.class.methods.len()).map(|at| program.flow(node, at)).find(makes)
}

/// The method the code is written in and, for a function object's body, those around it: a wait in any of them is
/// taken to be for what the body starts.
fn around(program: &Program, flow: &Rc<MethodFlow>) -> Vec<Rc<MethodFlow>> {
    std::iter::successors(Some(flow.clone()), |inner| maker(program, inner)).take(8).collect()
}

/// Whether the code waits for a future or a stage.
pub fn joins(program: &Program, walker: &Walker<'_>, flow: &Rc<MethodFlow>) -> bool {
    around(program, flow).iter().any(|method| walker.joined(method))
}

/// Whether what the node gives is what a caller of the method gets back.
pub fn handed(program: &Program, flow: &MethodFlow, at: usize) -> bool {
    maker(program, flow).is_none() && returns_result(flow, at)
}

/// Whether what the node gives reaches a `return` of the method.
fn returns_result(flow: &MethodFlow, at: usize) -> bool {
    let origins = Origins::new(flow);
    let gives = |index: usize| {
        flow.is(index, ARETURN) && origins.depends_on(flow.operands(index).first().copied(), |source| source == at)
    };
    flow.analyzed() && (0..flow.len()).any(gives)
}

fn waits(program: &Program, flow: &Rc<MethodFlow>) -> bool {
    let holds = |method: &Rc<MethodFlow>| {
        (0..method.len()).any(|at| method.call(at).is_some_and(|call| listed(program, WAITS, call)))
    };
    around(program, flow).iter().any(holds)
}

/// How the call starts work, `None` when it is no start of the JDK's or a task type's.
fn via(program: &Program, call: &Member) -> Option<&'static str> {
    let stage = call.name.ends_with("Async") && program.index.is_subtype(&call.owner, FUTURES[1]);
    if stage {
        Some("stage")
    } else if listed(program, SCHEDULERS, call) {
        Some("scheduler")
    } else if listed(program, THREADS, call) {
        Some("thread")
    } else {
        listed(program, EXECUTORS, call).then_some("executor")
    }
}

/// The name the code reads a value by.
fn named(flow: &MethodFlow, value: Option<Sources<'_>>) -> String {
    let origins = Origins::new(flow);
    let identity = origins.identity(value);
    let simple = |owner: &str| owner[owner.rfind('/').map_or(0, |slash| slash + 1)..].replace('$', ".");
    let read = |source: &u32| {
        let source = *source as usize;
        if flow.is(source, GETFIELD) || flow.is(source, GETSTATIC) {
            return flow.field(source).map(|field| format!("{}.{}", simple(&field.owner), field.name));
        }
        flow.call(source).map(|call| format!("{}.{}()", simple(&call.owner), call.name))
    };
    identity.terminals.items().iter().find_map(read).unwrap_or_default()
}

fn executor(flow: &MethodFlow, at: usize, call: &Member) -> String {
    let parameters = descriptor::arguments(&call.desc);
    let handed = parameters.iter().position(|kind| object_name(kind) == Some(EXECUTOR));
    match handed {
        Some(position) => named(flow, flow.argument(at, position)),
        None if call.name.ends_with("Async") => "common pool".to_string(),
        None if flow.is(at, INVOKESTATIC) => String::new(),
        None => named(flow, flow.receiver(at)),
    }
}

/// The methods of the function objects the node takes. A thread's task is the one its constructor took.
fn taken(program: &Program, flow: &Rc<MethodFlow>, at: usize) -> Vec<String> {
    let thread = flow.call(at).is_some_and(|call| &*call.name == "start" && &*call.desc == "()V");
    let consumer = if thread { constructed(flow, at) } else { Some(at) };
    let mut tasks = Vec::new();
    for lambda in program.lambdas(flow).iter().filter(|lambda| consumer.is_some() && lambda.consumer == consumer) {
        let bodies = lambda.bodies.iter();
        tasks.extend(bodies.map(|body| program::key(body.owner_name(), &body.def().name, &body.def().desc)));
        let reference = lambda.reference.iter();
        tasks.extend(reference.map(|target| program::key(&target.owner, &target.name, &target.desc)));
    }
    tasks
}

/// The constructor call of the object the node at `at` is called on.
fn constructed(flow: &MethodFlow, at: usize) -> Option<usize> {
    let origins = Origins::new(flow);
    let made = origins.identity(flow.receiver(at)).terminals;
    let [object] = made.items() else { return None };
    (*object as usize + 1..at).find(|index| {
        let constructor = flow.call(*index).is_some_and(|call| &*call.name == "<init>");
        constructor && origins.identity(flow.receiver(*index)).terminals.items() == [*object]
    })
}

pub fn direct(program: &Program, walker: &Walker<'_>, call: &Call) -> Option<Vec<Start>> {
    let (flow, at, target) = (&call.flow, call.index, &call.target);
    let via = via(program, target)?;
    flow.call(at)?;
    if !flow.analyzed() || waits(program, flow) || program.index.is_subtype(&target.owner, SYNCHRONOUS) {
        return Some(Vec::new());
    }
    let handle = object_name(descriptor::returns(&target.desc)).is_some_and(|kind| future(program, kind));
    if handle && joins(program, walker, flow) {
        return Some(Vec::new());
    }
    let (returned, executor) = (handle && handed(program, flow, at), executor(flow, at, target));
    let mut tasks = taken(program, flow, at);
    if tasks.is_empty() {
        tasks.push(String::new());
    }
    let start = |task| Start { returned, ..Start::new(via, executor.clone(), task) };
    Some(tasks.into_iter().map(start).collect())
}

/// A call to a project method that returns a future: a caller that waits for it has waited for what it handed
/// back, and one that does not return it keeps the handle to itself. `None` leaves the callee's summary as it is.
pub fn handed_back(
    program: &Program,
    summaries: &Summaries,
    walker: &Walker<'_>,
    call: &Call,
    label: &str,
) -> Option<Sum> {
    let (flow, at, target) = (&call.flow, call.index, &call.target);
    let kind = object_name(descriptor::returns(&target.desc))?;
    flow.call(at)?;
    program.declaration(&target.owner, &target.name, &target.desc)?;
    if !future(program, kind) || !flow.analyzed() {
        return None;
    }
    let (waited, returned) = (joins(program, walker, flow), handed(program, flow, at));
    let mut sum = Sum::default();
    for (kind, path) in summaries.of(program, &target.owner, &target.name, &target.desc).0 {
        let Some(mut start) = Start::decode(&kind) else { continue };
        if waited && start.returned {
            continue;
        }
        start.returned &= returned;
        let full = std::iter::once(label.to_string()).chain(path.iter().cloned()).collect();
        sum.0.push((start.encode(), Rc::new(full)));
    }
    Some(sum)
}
