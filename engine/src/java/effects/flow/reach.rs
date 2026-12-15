//! The nodes a method runs when nothing throws: those the entry reaches along jumps and fall-through, without the
//! edges into exception handlers. A call that only a `catch` or the exceptional copy of a `finally` reaches is
//! not an effect of the method's normal run; a call in the `try` or in the normal copy of the `finally` is.
use super::method::MethodFlow;
use crate::java::bytecode::code::Operand;
use crate::java::bytecode::code::opcodes::{ATHROW, GOTO, IRETURN, JSR, RET, RETURN};

/// Which nodes the entry reaches. `decided` answers, for a conditional jump, whether it always jumps
/// (`Some(true)`) or never does (`Some(false)`); `None` follows both ways. A method with `ret` (old subroutines)
/// is taken as reached everywhere, as its jumps back are not in the node list.
pub fn reach(flow: &MethodFlow, decided: &dyn Fn(usize) -> Option<bool>) -> Vec<bool> {
    let mut reached = vec![false; flow.len()];
    let mut stack = vec![0];
    while let Some(index) = stack.pop() {
        if index >= reached.len() || reached[index] {
            continue;
        }
        reached[index] = true;
        let Some(insn) = flow.insn(index) else {
            stack.push(index + 1);
            continue;
        };
        match &insn.operand {
            Operand::Var(_) if insn.opcode == RET => return vec![true; flow.len()],
            Operand::Jump(target) if insn.opcode == GOTO => stack.push(*target as usize),
            Operand::Jump(target) => {
                let jumps = if insn.opcode == JSR { None } else { decided(index) };
                if jumps != Some(false) {
                    stack.push(*target as usize);
                }
                if jumps != Some(true) {
                    stack.push(index + 1);
                }
            }
            Operand::Switch(switch) => {
                stack.push(switch.default as usize);
                stack.extend(switch.targets.iter().map(|target| *target as usize));
            }
            _ if (IRETURN..=RETURN).contains(&insn.opcode) || insn.opcode == ATHROW => {}
            _ => stack.push(index + 1),
        }
    }
    reached
}
