//! A `synchronized` method that only a memoizing supplier runs, as the loader it calls when its value is missing or
//! expired (#4210). The supplier already lets one load run at a time, so while the loader makes a remote call the lock
//! holds back no other caller. The method is private; nothing calls it but the supplier, through a method reference
//! or a lambda handed straight to it; and the class has no other `synchronized` method of the same kind
//! (static or instance) and no `synchronized` block.
use crate::java::bytecode::class::ACC_STATIC;
use crate::java::bytecode::code::opcodes::MONITORENTER;
use crate::java::bytecode::pool::Member;
use crate::java::effects::classes::index::{ACC_PRIVATE, ACC_SYNCHRONIZED};
use crate::java::effects::flow::method::MethodFlow;
use crate::java::effects::flow::program::Program;
use std::collections::HashSet;

const MEMOIZERS: &[(&str, &[&str])] = &[(
    "com/google/common/base/Suppliers",
    &["memoize", "memoizeWithExpiration"],
)];

fn memoizes(program: &Program, flow: &MethodFlow, consumer: Option<usize>) -> bool {
    consumer.and_then(|at| flow.call(at)).is_some_and(|call| {
        MEMOIZERS
            .iter()
            .any(|(owner, names)| names.contains(&&*call.name) && program.index.is_subtype(&call.owner, owner))
    })
}

pub(super) fn memoized_loader(program: &Program, loader: &MethodFlow) -> bool {
    let method = loader.def();
    if method.access & ACC_PRIVATE == 0 || method.access & ACC_SYNCHRONIZED == 0 {
        return false;
    }
    let is_loader = |member: &Member| {
        *member.owner == *loader.owner_name() && *member.name == *method.name && *member.desc == *method.desc
    };
    let Some((handed, referenced)) = handed_to_memo(program, loader, is_loader) else {
        return false;
    };
    let mut called = false;
    for flow in program.summarised().iter() {
        if locks_too(flow, loader) {
            return false;
        }
        if (0..flow.len())
            .filter_map(|at| flow.call(at))
            .any(|call| is_loader(call))
        {
            if !handed.contains(&flow.id) {
                return false;
            }
            called = true;
        }
    }
    referenced || called
}

/// The lambdas handed to something that keeps their answer, and whether the loader is one of them. Nothing when the
/// loader is also handed elsewhere.
fn handed_to_memo(
    program: &Program,
    loader: &MethodFlow,
    is_loader: impl Fn(&Member) -> bool,
) -> Option<(HashSet<usize>, bool)> {
    let mut handed = HashSet::new();
    let mut referenced = false;
    for flow in program.summarised().iter() {
        for lambda in program.lambdas(flow).iter() {
            let is_body = lambda.bodies.iter().any(|body| body.id == loader.id);
            let is_here = is_body || lambda.reference.as_deref().is_some_and(&is_loader);
            if memoizes(program, flow, lambda.consumer) {
                let others = lambda.bodies.iter().filter(|body| body.id != loader.id);
                handed.extend(others.map(|body| body.id));
            } else if is_here {
                return None;
            }
            referenced |= is_here;
        }
    }
    Some((handed, referenced))
}

/// Whether a method of the loader's class is `synchronized` like the loader, or has a `synchronized` block.
fn locks_too(flow: &MethodFlow, loader: &MethodFlow) -> bool {
    if flow.owner_name() != loader.owner_name() {
        return false;
    }
    let is_static = |flow: &MethodFlow| flow.def().access & ACC_STATIC != 0;
    let shares =
        flow.id != loader.id && flow.def().access & ACC_SYNCHRONIZED != 0 && is_static(flow) == is_static(loader);
    shares || (0..flow.len()).any(|at| flow.is(at, MONITORENTER))
}
