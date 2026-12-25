//! Calls the loop rule does not count as run by the code around them: a call only a `catch` handler reaches (the
//! failure path, not the per-item path), and the body of a function object kept for later where it is made (stored
//! in a field, handed to a setter that only keeps it, or given to a cache as the loader it runs on a miss).
use super::lambdas::Use;
use super::method::MethodFlow;
use super::origins::Origins;
use super::program::Program;
use super::walk::Walker;
use crate::java::bytecode::code::opcodes::{GETFIELD, GETSTATIC, INVOKESTATIC, PUTFIELD, PUTSTATIC};
use crate::java::bytecode::descriptor;
use crate::java::bytecode::pool::Member;

const CACHES: &[(&str, &[&str])] = &[
    ("com/google/common/cache/CacheBuilder", &["build"]),
    ("com/google/common/cache/Cache", &["get"]),
    ("com/github/benmanes/caffeine/cache/Caffeine", &["build", "buildAsync"]),
    ("com/github/benmanes/caffeine/cache/Cache", &["get"]),
    ("com/github/benmanes/caffeine/cache/AsyncCache", &["get"]),
    ("org/springframework/cache/Cache", &["get"]),
];

/// A one-argument `set...` method that keeps its argument: a project method whose body calls nothing (it stores the
/// argument), when the method that hands the function object over calls nothing more on the same receiver.
fn setter(program: &Program, flow: &MethodFlow, at: usize, call: &Member) -> bool {
    let name = call.name.strip_prefix("set").and_then(|rest| rest.chars().next());
    let shape = name.is_some_and(char::is_uppercase)
        && call.desc.ends_with(")V")
        && descriptor::argument_count(&call.desc) == 1;
    let Some((declaring, method)) = program
        .declaration(&call.owner, &call.name, &call.desc)
        .filter(|_| shape)
    else {
        return false;
    };
    let body = program.flow(&declaring, method);
    if !body.analyzed() || !flow.analyzed() || (0..body.len()).any(|index| body.call(index).is_some()) {
        return false;
    }
    let origins = Origins::new(flow);
    let receiver = origins.identity(flow.receiver(at)).terminals;
    let again = |index: usize| {
        flow.call(index).is_some() && !flow.is(index, INVOKESTATIC) && {
            let other = origins.identity(flow.receiver(index)).terminals;
            !other.is_empty() && other.items() == receiver.items()
        }
    };
    !receiver.is_empty() && !(at + 1..flow.len()).any(again)
}

fn cache(program: &Program, call: &Member) -> bool {
    CACHES
        .iter()
        .any(|(owner, names)| names.contains(&&*call.name) && program.index.is_subtype(&call.owner, owner))
}

/// Whether the value made at `made` is written to a field before any call takes it, and the method does not call
/// anything on that field afterwards (`this.task = () -> ...; this.task.run()` runs it where it is made).
fn stored(flow: &MethodFlow, made: usize) -> bool {
    if !flow.analyzed() {
        return false;
    }
    let origins = Origins::new(flow);
    let store = (made + 1..flow.len())
        .filter(|at| flow.is(*at, PUTFIELD) || flow.is(*at, PUTSTATIC))
        .find(|at| {
            let value = flow.operands(*at).last().copied();
            origins.identity(value).terminals.contains(made as u32)
        });
    let Some(field) = store.and_then(|at| flow.field(at)) else {
        return false;
    };
    let reads_field = |source: &u32| {
        let source = *source as usize;
        (flow.is(source, GETFIELD) || flow.is(source, GETSTATIC))
            && flow
                .field(source)
                .is_some_and(|read| read.owner == field.owner && read.name == field.name)
    };
    let invoked = |at: usize| {
        flow.call(at).is_some()
            && origins
                .identity(flow.receiver(at))
                .terminals
                .items()
                .iter()
                .any(reads_field)
    };
    !(store.unwrap_or(made) + 1..flow.len()).any(invoked)
}

/// Whether the function object runs later rather than where the method makes it.
pub fn deferred(program: &Program, flow: &MethodFlow, lambda: &Use) -> bool {
    match lambda.consumer.and_then(|at| flow.call(at)) {
        Some(call) => setter(program, flow, lambda.consumer.unwrap_or(0), call) || cache(program, call),
        None => stored(flow, lambda.index),
    }
}

/// Whether a function object made where only a `catch` reaches is still not run per item of the loop around: true
/// unless it is given to a call that runs it per element (`forEach`, a stream step), a loop of its own.
pub fn handler_made(program: &Program, flow: &MethodFlow, lambda: &Use) -> bool {
    let consumer = lambda.consumer.and_then(|at| flow.call(at));
    !consumer.is_some_and(|call| Walker::new(program, true).iterating(call))
}
