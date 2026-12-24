//! The nodes a method can run when some of its conditional jumps are known to go one way: those the entry reaches
//! along jumps, fall-through and into the handler of each `try` it reaches, as an exception can be the usual path.
use super::method::MethodFlow;
use crate::java::bytecode::code::{Operand, TryCatch};
use crate::java::bytecode::code::opcodes::{ATHROW, GOTO, IRETURN, JSR, RET, RETURN};

/// Which nodes the entry reaches. `decided` answers, for a conditional jump, whether it always jumps
/// (`Some(true)`) or never does (`Some(false)`); `None` follows both ways. A method with `ret` (old subroutines)
/// is taken as reached everywhere, as its jumps back are not in the node list.
pub fn reach(flow: &MethodFlow, decided: &dyn Fn(usize) -> Option<bool>) -> Vec<bool> {
    reach_from(flow, 0, decided, true, &|_, _| true)
}

/// The nodes that can run after the one at `index`, along jumps and fall-through; with `once` only along those
/// that go forward, so within the same round of a loop.
pub fn after(flow: &MethodFlow, index: usize, once: bool) -> Vec<bool> {
    reach_from(flow, index + 1, &|_| None, false, &|from, to| !once || to > from)
}

/// Whether the method runs the node at `then` whenever it goes on from the one at `index` to a return.
pub fn always(flow: &MethodFlow, index: usize, then: usize) -> bool {
    let around = reach_from(flow, index + 1, &|_| None, false, &|_, to| to != then);
    let returns = |at: usize| flow.insn(at).is_some_and(|insn| (IRETURN..=RETURN).contains(&insn.opcode));
    then == index + 1 || !(0..flow.len()).any(|at| around[at] && returns(at))
}

/// The nodes only a `catch` (or `finally`) handler reaches: those the entry reaches through a handler but not along
/// jumps and fall-through alone. A `finally` body that also runs on the normal path keeps its inline copy there.
/// A loop that starts inside the handler runs per item of its own, so its nodes are not taken as handled only.
pub fn handled_only(flow: &MethodFlow) -> Vec<bool> {
    let along = |handlers: bool| reach_from(flow, 0, &|_| None, handlers, &|_, _| true);
    let plain = along(false);
    let mut only: Vec<bool> = along(true).into_iter().zip(plain).map(|(all, plain)| all && !plain).collect();
    for index in 0..flow.len() {
        let back = flow.jump(index).filter(|target| *target <= index && only.get(*target).copied().unwrap_or(false));
        if let Some(start) = back {
            only[start..=index].iter_mut().for_each(|node| *node = false);
        }
    }
    only
}

/// `follow` tells whether to go from a node to the next.
fn reach_from(
    flow: &MethodFlow,
    start: usize,
    decided: &dyn Fn(usize) -> Option<bool>,
    handlers: bool,
    follow: &dyn Fn(usize, usize) -> bool,
) -> Vec<bool> {
    let blocks = flow.def().code.as_ref().map_or(&[][..], |code| &code.try_catch[..]);
    let mut reached = vec![false; flow.len()];
    let mut stack = vec![start];
    while let Some(index) = stack.pop() {
        if index >= reached.len() || reached[index] {
            continue;
        }
        reached[index] = true;
        let known = stack.len();
        let covers = |block: &&TryCatch| (block.start as usize..block.end as usize).contains(&index);
        if handlers {
            stack.extend(blocks.iter().filter(covers).map(|block| block.handler as usize));
        }
        match flow.insn(index).map(|insn| (insn, &insn.operand)) {
            None => stack.push(index + 1),
            Some((insn, Operand::Var(_))) if insn.opcode == RET => return vec![true; flow.len()],
            Some((insn, Operand::Jump(target))) if insn.opcode == GOTO => stack.push(*target as usize),
            Some((insn, Operand::Jump(target))) => {
                let jumps = if insn.opcode == JSR { None } else { decided(index) };
                if jumps != Some(false) {
                    stack.push(*target as usize);
                }
                if jumps != Some(true) {
                    stack.push(index + 1);
                }
            }
            Some((_, Operand::Switch(switch))) => {
                stack.push(switch.default as usize);
                stack.extend(switch.targets.iter().map(|target| *target as usize));
            }
            Some((insn, _)) if (IRETURN..=RETURN).contains(&insn.opcode) || insn.opcode == ATHROW => {}
            _ => stack.push(index + 1),
        }
        let next: Vec<_> = stack.drain(known..).filter(|to| follow(index, *to)).collect();
        stack.extend(next);
    }
    reached
}
