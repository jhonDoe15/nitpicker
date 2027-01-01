//! The nodes a method can run when some of its conditional jumps are known to go one way: those the entry reaches
//! along jumps, fall-through and into the handler of each `try` it reaches, as an exception can be the usual path.
use super::method::MethodFlow;
use crate::java::bytecode::code::opcodes::{ATHROW, GOTO, IRETURN, JSR, RET, RETURN};
use crate::java::bytecode::code::{Operand, TryCatch};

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

/// The nodes that can run after the node at `start`, that node included.
pub fn from(flow: &MethodFlow, start: usize) -> Vec<bool> {
    reach_from(flow, start, &|_| None, false, &|_, _| true)
}

/// The nodes that can run from the node at `start` on, before the one at `end` runs.
pub fn until(flow: &MethodFlow, start: usize, end: usize) -> Vec<bool> {
    reach_from(flow, start, &|_| None, false, &|_, to| to != end)
}

/// The nodes that can run from the node at `start` on along `decided` jumps, going only into nodes `enters` takes.
pub fn within(
    flow: &MethodFlow,
    start: usize,
    decided: &dyn Fn(usize) -> Option<bool>,
    enters: &dyn Fn(usize) -> bool,
) -> Vec<bool> {
    reach_from(flow, start, decided, false, &|_, to| enters(to))
}

/// The nodes that can run while the local in `slot` still holds what the caller gave: no store to it ran before.
pub fn before_a_store(flow: &MethodFlow, slot: u32) -> Vec<bool> {
    let stores = |at: usize| flow.var(at) == Some(slot) && !super::origins::is_load(flow, at);
    reach_from(flow, 0, &|_| None, true, &|from, _| !stores(from))
}

/// Whether the method runs the node at `then` whenever it goes on from the one at `index` to a return.
pub fn always(flow: &MethodFlow, index: usize, then: usize) -> bool {
    let around = reach_from(flow, index + 1, &|_| None, false, &|_, to| to != then);
    let returns = |at: usize| {
        flow.insn(at)
            .is_some_and(|insn| (IRETURN..=RETURN).contains(&insn.opcode))
    };
    then == index + 1 || !(0..flow.len()).any(|at| around[at] && returns(at))
}

/// The nodes the entry reaches along jumps and fall-through alone, without an exception.
pub fn unhandled(flow: &MethodFlow) -> Vec<bool> {
    reach_from(flow, 0, &|_| None, false, &|_, _| true)
}

/// The nodes only a `catch` (or `finally`) handler reaches: those the entry reaches through a handler but not along
/// jumps and fall-through alone. A `finally` body that also runs on the normal path keeps its inline copy there.
/// A loop that starts inside the handler runs per item of its own, so its nodes are not taken as handled only.
pub fn handled_only(flow: &MethodFlow) -> Vec<bool> {
    let all = reach(flow, &|_| None);
    let mut only: Vec<bool> = all
        .into_iter()
        .zip(unhandled(flow))
        .map(|(all, plain)| all && !plain)
        .collect();
    for index in 0..flow.len() {
        let back = flow
            .jump(index)
            .filter(|target| *target <= index && only.get(*target).copied().unwrap_or(false));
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
        if !onward(flow, index, decided, &mut stack) {
            return vec![true; flow.len()];
        }
        let next: Vec<_> = stack.drain(known..).filter(|to| follow(index, *to)).collect();
        stack.extend(next);
    }
    reached
}

/// Puts the nodes that can run right after `index` on `next`, handlers left out; `false` for `ret`, whose way back is
/// not in the node list.
fn onward(flow: &MethodFlow, index: usize, decided: &dyn Fn(usize) -> Option<bool>, next: &mut Vec<usize>) -> bool {
    let Some(insn) = flow.insn(index) else {
        next.push(index + 1);
        return true;
    };
    match &insn.operand {
        Operand::Var(_) if insn.opcode == RET => return false,
        Operand::Jump(target) if insn.opcode == GOTO => next.push(*target as usize),
        Operand::Jump(target) => {
            let jumps = if insn.opcode == JSR { None } else { decided(index) };
            if jumps != Some(false) {
                next.push(*target as usize);
            }
            if jumps != Some(true) {
                next.push(index + 1);
            }
        }
        Operand::Switch(switch) => {
            next.push(switch.default as usize);
            next.extend(switch.targets.iter().map(|target| *target as usize));
        }
        _ if (IRETURN..=RETURN).contains(&insn.opcode) || insn.opcode == ATHROW => {}
        _ => next.push(index + 1),
    }
    true
}

/// The nodes from `start` to `end`, a loop, that no path inside it leads from back to `start`: those of a branch that
/// always returns, throws or breaks out. An exception leads into every handler around the node, so a node in a `try`
/// whose `catch` goes on with the next item is not one of them. Empty when there are none.
pub(super) fn leaving(flow: &MethodFlow, start: usize, end: usize) -> Vec<bool> {
    let out = |index: usize| {
        let Some(insn) = flow.insn(index) else { return false };
        match &insn.operand {
            Operand::Jump(target) => insn.opcode == GOTO && !(start..=end).contains(&(*target as usize)),
            Operand::Switch(_) => true,
            _ => (IRETURN..=RETURN).contains(&insn.opcode) || insn.opcode == ATHROW,
        }
    };
    if !(start..=end).any(out) {
        return Vec::new();
    }
    let blocks = flow.def().code.as_ref().map_or(&[][..], |code| &code.try_catch[..]);
    let mut before: Vec<Vec<usize>> = vec![Vec::new(); end - start + 1];
    let mut next = Vec::new();
    for index in start..=end {
        next.clear();
        if !onward(flow, index, &|_| None, &mut next) {
            return Vec::new();
        }
        let covers = |block: &&TryCatch| (block.start as usize..block.end as usize).contains(&index);
        next.extend(blocks.iter().filter(covers).map(|block| block.handler as usize));
        for target in next.iter().filter(|target| (start..=end).contains(*target)) {
            before[target - start].push(index);
        }
    }
    let mut leaves = vec![true; before.len()];
    let mut stack = vec![start];
    while let Some(index) = stack.pop() {
        if std::mem::replace(&mut leaves[index - start], false) {
            stack.extend(&before[index - start]);
        }
    }
    if leaves.contains(&true) { leaves } else { Vec::new() }
}
