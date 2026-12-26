//! Whether all code a method runs is known: it and the project methods it calls hand nothing on to an object whose
//! class the view cannot tell (#5823).
use crate::java::bytecode::code::Operand;
use crate::java::bytecode::pool::{Const, Member};
use crate::java::effects::flow::program::{self, Program};
use rustc_hash::FxHashSet;
use std::sync::Arc;

/// Library interfaces whose methods run code the caller made.
const RUNNERS: &[&str] = &["java/lang/Runnable", "java/util/concurrent/Callable"];

pub(super) fn settled(program: &Program, method: &Arc<Member>) -> bool {
    let mut seen = FxHashSet::default();
    let mut open = vec![method.clone()];
    while let Some(method) = open.pop() {
        let (owner, name, desc) = (&*method.owner, &*method.name, &*method.desc);
        if owner.starts_with("java/util/function/") || RUNNERS.contains(&owner) {
            return false;
        }
        let Some((declaring, at)) = program.declaration(owner, name, desc) else {
            continue;
        };
        if program.kinds.direct(owner, name, desc).is_some() {
            continue;
        }
        if program::is_abstract(declaring.method(at)) || program.replaced(owner, name, desc) {
            return false;
        }
        if seen.insert(program::key(&declaring.class.name, name, desc)) {
            let code = declaring.method(at).code.iter().flat_map(|code| &code.nodes);
            open.extend(code.filter_map(|node| called(&node.insn()?.operand)));
        }
    }
    true
}

/// The method an instruction calls, or the one the function object it makes runs.
fn called(operand: &Operand) -> Option<Arc<Member>> {
    match operand {
        Operand::Method(member) => Some(member.clone()),
        Operand::Dynamic(call) => call.arguments.iter().find_map(|argument| match argument {
            Const::Handle(handle) => Some(handle.member.clone()),
            _ => None,
        }),
        _ => None,
    }
}
