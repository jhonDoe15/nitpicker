//! Whether one instruction can run after another without a third in between, along jumps and fall-through.
use super::keys::{self, Key};
use crate::java::bytecode::code::Operand;
use crate::java::bytecode::code::opcodes::{ATHROW, GOTO, IFEQ, IFNE, IFNONNULL, IFNULL, IRETURN, JSR, RET, RETURN};
use crate::java::effects::flow::method::MethodFlow;
use crate::java::effects::flow::program::Program;
use std::collections::HashSet;

fn next(flow: &MethodFlow, index: usize) -> Vec<usize> {
    let Some(insn) = flow.insn(index) else {
        return vec![index + 1];
    };
    match &insn.operand {
        Operand::Jump(target) if insn.opcode == GOTO => vec![*target as usize],
        Operand::Jump(target) => vec![*target as usize, index + 1],
        Operand::Switch(switch) => std::iter::once(&switch.default)
            .chain(&switch.targets)
            .map(|target| *target as usize)
            .collect(),
        _ if (IRETURN..=RETURN).contains(&insn.opcode) || insn.opcode == ATHROW => Vec::new(),
        _ => vec![index + 1],
    }
}

/// The steps from a jump to the next instruction that are taken only when the load at `load` found nothing.
pub fn nothing_found(program: &Program, flow: &MethodFlow, load: usize) -> HashSet<(usize, usize)> {
    let found = |value| keys::of(program, flow, value) == Some(Key::Made(load));
    let steps = (0..flow.len()).filter_map(|index| {
        let insn = flow.insn(index)?;
        let Operand::Jump(target) = &insn.operand else {
            return None;
        };
        let value = flow.operands(index).first().copied();
        let jumps_on_nothing = match insn.opcode {
            IFNULL | IFNONNULL if found(value) => insn.opcode == IFNULL,
            IFEQ | IFNE => {
                let at = *value?.first()? as usize;
                let call = flow.call(at)?;
                if &*call.owner != "java/util/Optional" || !found(flow.receiver(at)) {
                    return None;
                }
                match &*call.name {
                    "isPresent" => insn.opcode == IFEQ,
                    "isEmpty" => insn.opcode == IFNE,
                    _ => return None,
                }
            }
            _ => return None,
        };
        Some((index, if jumps_on_nothing { *target as usize } else { index + 1 }))
    });
    steps.collect()
}

/// Whether `to` can run after `from` with none of the nodes `barred` in between and none of the steps `closed`. A
/// failed statement ends the transaction, so the way into a `catch` is no path. A method with old subroutines (`jsr`)
/// has none.
pub fn leads(
    flow: &MethodFlow,
    from: usize,
    to: usize,
    barred: &dyn Fn(usize) -> bool,
    closed: &HashSet<(usize, usize)>,
) -> bool {
    if (0..flow.len()).any(|index| flow.is(index, JSR) || flow.is(index, RET)) {
        return false;
    }
    let mut seen = vec![false; flow.len()];
    let mut open = next(flow, from);
    while let Some(index) = open.pop() {
        if index == to {
            return true;
        }
        if index >= seen.len() || seen[index] || barred(index) {
            continue;
        }
        seen[index] = true;
        open.extend(
            next(flow, index)
                .into_iter()
                .filter(|step| !closed.contains(&(index, *step))),
        );
    }
    false
}
