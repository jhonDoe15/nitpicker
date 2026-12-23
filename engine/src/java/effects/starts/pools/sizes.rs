//! How large an executor is, read from the code that makes it.
use super::Size;
use crate::java::bytecode::code::Operand;
use crate::java::bytecode::code::opcodes::{ICONST_0, ICONST_5, ICONST_M1, NEW};
use crate::java::bytecode::descriptor::object_name;
use crate::java::bytecode::pool::Const;
use crate::java::effects::flow::method::{MethodFlow, Sources};
use crate::java::effects::flow::origins::Origins;

const FACTORIES: &str = "java/util/concurrent/Executors";
const POOL: &str = "java/util/concurrent/ThreadPoolExecutor";
const SPRING_POOL: &str = "org/springframework/scheduling/concurrent/ThreadPoolTaskExecutor";
const HANDOFF: &str = "java/util/concurrent/SynchronousQueue";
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
    count.and_then(|count| u32::try_from(count.max(1)).ok()).map_or(Size::Unknown, Size::Threads)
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
        let Some(call) = flow.call(index) else {
            continue;
        };
        let operands = flow.operands(index);
        let receiver = usize::from(operands.len() > crate::java::bytecode::descriptor::argument_count(&call.desc));
        if receiver == 1 && is_it(operands.first().copied()) {
            own.push(index);
        }
        handed |= operands.iter().skip(receiver).any(|value| is_it(Some(*value)));
    }
    (own, handed)
}

/// A `ThreadPoolExecutor`: work waits behind its core threads unless the queue only hands it over.
fn pool(flow: &MethodFlow, at: usize) -> Size {
    let (calls, _) = uses(flow, at);
    let named = |index: &usize, name: &str| flow.call(*index).is_some_and(|call| &*call.name == name);
    if calls.iter().any(|index| named(index, "setCorePoolSize")) {
        return Size::Unknown;
    }
    let Some(constructor) = calls.iter().copied().find(|index| named(index, "<init>")) else {
        return Size::Unknown;
    };
    let queue = Origins::new(flow).identity(flow.argument(constructor, 4)).terminals;
    let [queue] = queue.items() else {
        return Size::Unknown;
    };
    match class_of(flow, *queue as usize) {
        Some(HANDOFF) => Size::Open,
        Some(_) => threads(number(flow, flow.argument(constructor, 0))),
        None => Size::Unknown,
    }
}

/// A `ThreadPoolTaskExecutor`: one core thread and an unbounded queue unless its setters say otherwise.
fn spring(flow: &MethodFlow, at: usize) -> Size {
    let (calls, handed) = uses(flow, at);
    let set = |name: &str| {
        let found = calls.iter().copied().filter(|index| flow.call(*index).is_some_and(|call| &*call.name == name));
        found.collect::<Vec<_>>()
    };
    let one = |name: &str, default: i32| match set(name).as_slice() {
        [] => Some(default),
        [index] => number(flow, flow.argument(*index, 0)),
        _ => None,
    };
    if handed || !set("setVirtualThreads").is_empty() {
        return Size::Unknown;
    }
    match one("setQueueCapacity", i32::MAX) {
        Some(capacity) if capacity <= 0 => Size::Open,
        Some(_) => threads(one("setCorePoolSize", 1)),
        None => Size::Unknown,
    }
}

/// The class name a field or return type descriptor gives.
pub(super) fn named_class(desc: &str) -> Option<&str> {
    object_name(desc)
}
