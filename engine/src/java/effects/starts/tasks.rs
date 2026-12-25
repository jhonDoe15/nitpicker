//! The starts the JDK and Spring's task types make.
use super::Start;
use super::handles::{self, Calls, Made, listed};
use super::pools::{Pool, Pools, Size};
use crate::java::bytecode::code::Operand;
use crate::java::bytecode::code::opcodes::{GETFIELD, GETSTATIC, INVOKESTATIC, NEW};
use crate::java::bytecode::descriptor::{self, object_name};
use crate::java::bytecode::pool::Member;
use crate::java::effects::flow::method::{MethodFlow, Sources};
use crate::java::effects::flow::origins::Origins;
use crate::java::effects::flow::program::{self, Program};
use crate::java::effects::kinds::summaries::Call;
use std::rc::Rc;

const STAGE: &str = "java/util/concurrent/CompletionStage";
const EXECUTOR: &str = "java/util/concurrent/Executor";
const RUNNING: &[&str] = &[
    EXECUTOR,
    "org/springframework/scheduling/TaskScheduler",
    "java/util/Timer",
];
const SYNCHRONOUS: &str = "org/springframework/core/task/SyncTaskExecutor";
const EXECUTORS: Calls = &[
    (EXECUTOR, &["execute"]),
    ("java/util/concurrent/ExecutorService", &["submit"]),
    (
        "org/springframework/core/task/AsyncTaskExecutor",
        &["submit", "submitCompletable", "submitListenable"],
    ),
    ("java/util/concurrent/CompletionService", &["submit"]),
    ("java/util/concurrent/ForkJoinTask", &["fork"]),
];
const SCHEDULERS: Calls = &[
    (
        "java/util/concurrent/ScheduledExecutorService",
        &["schedule", "scheduleAtFixedRate", "scheduleWithFixedDelay"],
    ),
    ("java/util/Timer", &["schedule", "scheduleAtFixedRate"]),
    (
        "org/springframework/scheduling/TaskScheduler",
        &["schedule", "scheduleAtFixedRate", "scheduleWithFixedDelay"],
    ),
];
const THREADS: Calls = &[
    ("java/lang/Thread", &["start", "startVirtualThread"]),
    ("java/lang/Thread$Builder", &["start"]),
];

/// How the call starts work, `None` when it is no start of the JDK's or a task type's.
pub(super) fn via(program: &Program, call: &Member) -> Option<&'static str> {
    if call.name.ends_with("Async") && program.index.is_subtype(&call.owner, STAGE) {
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
    let identity = Origins::new(flow).identity(value);
    let simple = |owner: &str| owner[owner.rfind('/').map_or(0, |slash| slash + 1)..].replace('$', ".");
    let read = |source: &u32| {
        let source = *source as usize;
        if flow.is(source, GETFIELD) || flow.is(source, GETSTATIC) {
            return flow
                .field(source)
                .map(|field| format!("{}.{}", simple(&field.owner), field.name));
        }
        flow.call(source)
            .map(|call| format!("{}.{}()", simple(&call.owner), call.name))
    };
    identity.terminals.items().iter().find_map(read).unwrap_or_default()
}

/// The value that runs the work: the executor passed, or the object called.
fn runner<'f>(flow: &'f MethodFlow, at: usize, call: &Member) -> (Option<usize>, Option<Sources<'f>>) {
    if flow.call(at).is_none() {
        return (None, flow.operands(at).first().copied());
    }
    let parameters = descriptor::arguments(&call.desc);
    match parameters.iter().position(|kind| object_name(kind) == Some(EXECUTOR)) {
        Some(position) => (Some(position), flow.argument(at, position)),
        None if flow.is(at, INVOKESTATIC) => (None, None),
        None => (None, flow.receiver(at)),
    }
}

/// The class of the object a value is, when the method makes it.
fn new_class(flow: &MethodFlow, value: Option<Sources<'_>>) -> Option<String> {
    let terminals = Origins::new(flow).identity(value).terminals;
    terminals
        .items()
        .iter()
        .find_map(|at| match &flow.insn(*at as usize)?.operand {
            Operand::Type(desc) if flow.is(*at as usize, NEW) => Some(desc.to_string()),
            _ => None,
        })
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

/// The methods that run apart: those of the function objects the node takes, else of an object made for it.
fn taken(program: &Program, flow: &Rc<MethodFlow>, at: usize, executor: Option<usize>) -> Vec<String> {
    if flow.call(at).is_none() {
        return Vec::new();
    }
    let thread = flow
        .call(at)
        .is_some_and(|call| &*call.name == "start" && &*call.desc == "()V");
    let consumer = if thread { constructed(flow, at) } else { Some(at) };
    let mut tasks = Vec::new();
    let mine = |lambda: &&crate::java::effects::flow::lambdas::Use| {
        consumer.is_some() && lambda.consumer == consumer && Some(lambda.argument) != executor
    };
    for lambda in program.lambdas(flow).iter().filter(mine) {
        let bodies = lambda.bodies.iter();
        tasks.extend(bodies.map(|body| program::key(body.owner_name(), &body.def().name, &body.def().desc)));
        let reference = lambda.reference.iter();
        tasks.extend(reference.map(|target| program::key(&target.owner, &target.name, &target.desc)));
    }
    if tasks.is_empty() {
        let object = if thread {
            flow.receiver(at)
        } else {
            flow.argument(at, 0)
        };
        let runs = |class: String| {
            let of = |name: &str| {
                program
                    .declaration(&class, name, "()V")
                    .map(|_| program::key(&class, name, "()V"))
            };
            of("run").or_else(|| of("compute"))
        };
        tasks.extend(new_class(flow, object).and_then(runs));
    }
    tasks
}

pub fn direct(program: &Program, pools: &Pools, call: &Call) -> Option<Vec<Start>> {
    let (flow, at, target) = (&call.flow, call.index, &call.target);
    let via = via(program, target)?;
    if !flow.analyzed() {
        return Some(Vec::new());
    }
    let (position, value) = runner(flow, at, target);
    // A stage without an executor runs on its default one, not on the object it is called on.
    let value = value.filter(|_| via != "stage" || position.is_some());
    let synchronous = handles::holds_made(program, flow, value, Made::Synchronous);
    let runs = RUNNING.iter().any(|kind| program.index.is_subtype(&target.owner, kind));
    let pool = match value {
        _ if via == "thread" => Pool {
            size: Size::Open,
            ..Pool::default()
        },
        None if target.name.ends_with("Async") => Pool {
            id: "common".to_string(),
            size: Size::Unknown,
        },
        Some(value) if position.is_some() || runs => pools.of(program, flow, Some(value)),
        _ => Pool::default(),
    };
    if synchronous || pool.size == Size::Inline || program.index.is_subtype(&target.owner, SYNCHRONOUS) {
        return Some(Vec::new());
    }
    let executor = match value {
        Some(value) => named(flow, Some(value)),
        None if target.name.ends_with("Async") => "common pool".to_string(),
        None => String::new(),
    };
    let (returned, waited) = handles::outcome(program, flow, at, !target.desc.ends_with(")V"));
    let mut tasks = taken(program, flow, at, position);
    if tasks.is_empty() {
        tasks.push(String::new());
    }
    let start = |task| Start {
        returned,
        waited,
        pool: pool.clone(),
        ..Start::new(via, executor.clone(), task)
    };
    Some(tasks.into_iter().map(start).collect())
}
