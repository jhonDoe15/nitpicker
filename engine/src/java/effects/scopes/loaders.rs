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
    let all = program.summarised();
    let mut handed = HashSet::new();
    let mut referenced = false;
    for flow in all.iter() {
        for lambda in program.lambdas(flow).iter() {
            let memo = memoizes(program, flow, lambda.consumer);
            let names = |member: &Member| {
                *member.owner == *loader.owner_name() && *member.name == *method.name && *member.desc == *method.desc
            };
            if lambda.reference.as_deref().is_some_and(names) {
                if !memo {
                    return false;
                }
                referenced = true;
            }
            for body in &lambda.bodies {
                if body.id == loader.id {
                    if !memo {
                        return false;
                    }
                    referenced = true;
                } else if memo {
                    handed.insert(body.id);
                }
            }
        }
    }
    let is_static = method.access & ACC_STATIC != 0;
    for flow in all.iter() {
        let same_class = flow.owner_name() == loader.owner_name();
        let def = flow.def();
        let shares = same_class
            && flow.id != loader.id
            && def.access & ACC_SYNCHRONIZED != 0
            && (def.access & ACC_STATIC != 0) == is_static;
        if shares || (same_class && (0..flow.len()).any(|at| flow.is(at, MONITORENTER))) {
            return false;
        }
        let calls = (0..flow.len()).filter_map(|at| flow.call(at)).any(|call| {
            *call.owner == *loader.owner_name() && *call.name == *method.name && *call.desc == *method.desc
        });
        if calls {
            if !handed.contains(&flow.id) {
                return false;
            }
            referenced = true;
        }
    }
    referenced
}
