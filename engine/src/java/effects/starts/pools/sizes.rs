//! How large an executor is, read from the code that makes it.
use super::Size;
use crate::java::bytecode::code::Operand;
use crate::java::bytecode::code::opcodes::{ICONST_0, ICONST_5, ICONST_M1, NEW};
use crate::java::bytecode::descriptor;
use crate::java::bytecode::pool::Const;
use crate::java::effects::flow::method::{MethodFlow, Sources};
use crate::java::effects::flow::origins::Origins;

const FACTORIES: &str = "java/util/concurrent/Executors";
const POOL: &str = "java/util/concurrent/ThreadPoolExecutor";
const SPRING_POOL: &str = "org/springframework/scheduling/concurrent/ThreadPoolTaskExecutor";
const HANDOFF: &str = "java/util/concurrent/SynchronousQueue";
const UNBOUNDED: &[&str] = &[
    "java/util/concurrent/LinkedBlockingQueue",
    "java/util/concurrent/LinkedBlockingDeque",
];
const SIMPLE: &str = "org/springframework/core/task/SimpleAsyncTaskExecutor";
const SYNCHRONOUS: &str = "org/springframework/core/task/SyncTaskExecutor";

/// The `int` a value is, when it is one constant.
fn number(flow: &MethodFlow, value: Option<Sources<'_>>) -> Option<i32> {
    let identity = Origins::new(flow).identity(value);
    if !identity.slots.is_empty() {
        return None;
    }
    let [at] = identity.terminals.items() else {
        return None;
    };
    let at = *at as usize;
    let opcode = flow.opcode(at);
    if (i32::from(ICONST_M1)..=i32::from(ICONST_5)).contains(&opcode) {
        return Some(opcode - i32::from(ICONST_0));
    }
    match &flow.insn(at)?.operand {
        Operand::Int(number) => Some(*number),
        Operand::Ldc(Const::Int(number)) => Some(*number),
        _ => None,
    }
}

fn threads(count: Option<i32>) -> Size {
    count
        .and_then(|count| u32::try_from(count.max(1)).ok())
        .map_or(Size::Unknown, Size::Threads)
}

fn class_of(flow: &MethodFlow, at: usize) -> Option<&str> {
    match &flow.insn(at)?.operand {
        Operand::Type(desc) if flow.is(at, NEW) => Some(desc),
        _ => None,
    }
}

/// The size of the executor the node at `at` makes; `None` when it makes none that is known.
pub(super) fn made(flow: &MethodFlow, at: usize) -> Option<Size> {
    if let Some(call) = flow.call(at).filter(|call| &*call.owner == FACTORIES) {
        return Some(match &*call.name {
            "newFixedThreadPool" | "newScheduledThreadPool" => threads(number(flow, flow.argument(at, 0))),
            "newSingleThreadExecutor" | "newSingleThreadScheduledExecutor" => Size::Threads(1),
            "newCachedThreadPool" | "newVirtualThreadPerTaskExecutor" | "newThreadPerTaskExecutor" => Size::Open,
            "newWorkStealingPool" => Size::Unknown,
            _ => return None,
        });
    }
    match class_of(flow, at)? {
        POOL => Some(pool(flow, at)),
        SPRING_POOL => Some(spring(flow, at)),
        SIMPLE => Some(Size::Open),
        SYNCHRONOUS => Some(Size::Inline),
        _ => None,
    }
}

/// The calls on the object made at `at`, and whether it is handed to another call, which may change it.
fn uses(flow: &MethodFlow, at: usize) -> (Vec<usize>, bool) {
    let origins = Origins::new(flow);
    let is_it = |value: Option<Sources<'_>>| origins.identity(value).terminals.contains(at as u32);
    let (mut own, mut handed) = (Vec::new(), false);
    for index in 0..flow.len() {
        let Some(call) = flow.call(index) else { continue };
        let operands = flow.operands(index);
        let receiver = usize::from(operands.len() > descriptor::argument_count(&call.desc));
        if receiver == 1 && is_it(operands.first().copied()) {
            own.push(index);
        }
        handed |= operands.iter().skip(receiver).any(|value| is_it(Some(*value)));
    }
    (own, handed)
}

/// The one constant a sizing call passes, or `default` without a call. A call on only some paths shows no size.
fn set(flow: &MethodFlow, at: usize, calls: &[usize], name: &str, default: i32) -> Option<i32> {
    let mut found = calls
        .iter()
        .copied()
        .filter(|index| flow.call(*index).is_some_and(|call| &*call.name == name));
    let Some(index) = found.next() else {
        return Some(default);
    };
    let branches = (at..index).any(|between| flow.jump(between).is_some());
    (found.next().is_none() && !branches)
        .then(|| number(flow, flow.argument(index, 0)))
        .flatten()
}

/// Whether the queue never fills, so that no thread beyond the core ones is ever started.
fn endless(flow: &MethodFlow, queue: usize) -> bool {
    let unbounded = class_of(flow, queue).is_some_and(|class| UNBOUNDED.contains(&class));
    let (calls, _) = uses(flow, queue);
    let no_capacity = |index: &usize| {
        flow.call(*index)
            .is_some_and(|call| &*call.name == "<init>" && &*call.desc == "()V")
    };
    unbounded && calls.iter().any(no_capacity)
}

/// A `ThreadPoolExecutor`: work waits behind its core threads unless the queue only hands it over. A queue that can
/// fill lets it grow to its maximum, so then both must agree.
fn pool(flow: &MethodFlow, at: usize) -> Size {
    let (calls, _) = uses(flow, at);
    let named = |index: &usize, name: &str| flow.call(*index).is_some_and(|call| &*call.name == name);
    let resized = |index: &usize| named(index, "setCorePoolSize") || named(index, "setMaximumPoolSize");
    if calls.iter().any(resized) {
        return Size::Unknown;
    }
    let Some(constructor) = calls.iter().copied().find(|index| named(index, "<init>")) else {
        return Size::Unknown;
    };
    let queue = Origins::new(flow).identity(flow.argument(constructor, 4)).terminals;
    let [queue] = queue.items() else { return Size::Unknown };
    let queue = *queue as usize;
    let core = number(flow, flow.argument(constructor, 0));
    match class_of(flow, queue) {
        Some(HANDOFF) => Size::Open,
        Some(_) if endless(flow, queue) || core == number(flow, flow.argument(constructor, 1)) => threads(core),
        _ => Size::Unknown,
    }
}

/// A `ThreadPoolTaskExecutor`: one core thread, no maximum and an endless queue unless its setters say otherwise.
fn spring(flow: &MethodFlow, at: usize) -> Size {
    let (calls, handed) = uses(flow, at);
    if handed
        || calls
            .iter()
            .any(|index| flow.call(*index).is_some_and(|call| &*call.name == "setVirtualThreads"))
    {
        return Size::Unknown;
    }
    let capacity = set(flow, at, &calls, "setQueueCapacity", i32::MAX);
    let core = set(flow, at, &calls, "setCorePoolSize", 1);
    match capacity {
        Some(capacity) if capacity <= 0 => Size::Open,
        Some(i32::MAX) => threads(core),
        Some(_) if core == set(flow, at, &calls, "setMaxPoolSize", i32::MAX) => threads(core),
        _ => Size::Unknown,
    }
}
