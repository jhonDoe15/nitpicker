//! ASM's `Subroutine` and `Analyzer.findSubroutines`: which `jsr` subroutine each node belongs to, the locals a
//! subroutine uses, and the `jsr` nodes that call it, so that a `ret` returns to the node after each caller.
use super::{Analysed, Unanalyzable};
use crate::java::bytecode::code::opcodes::{
    ATHROW, DLOAD, DSTORE, GOTO, IINC, IRETURN, JSR, LLOAD, LOOKUPSWITCH, LSTORE, RET, RETURN, TABLESWITCH,
};
use crate::java::bytecode::code::{Code, Insn, Operand};
use std::collections::{HashSet, VecDeque};

/// ASM's `Subroutine`: `start` is the node a `jsr` jumps to, `None` for the method body itself.
#[derive(Debug, Clone)]
pub(super) struct Subroutine {
    pub start: Option<u32>,
    pub locals_used: Vec<bool>,
    pub callers: Vec<u32>,
}

impl Subroutine {
    pub fn new(start: Option<u32>, max_locals: usize, caller: Option<u32>) -> Subroutine {
        Subroutine {
            start,
            locals_used: vec![false; max_locals],
            callers: caller.into_iter().collect(),
        }
    }

    /// `Subroutine.merge`: adds the locals the other one uses and, for the same subroutine, its callers.
    pub fn merge(&mut self, other: &Subroutine) -> bool {
        let mut changed = false;
        for (mine, theirs) in self.locals_used.iter_mut().zip(&other.locals_used) {
            if *theirs && !*mine {
                *mine = true;
                changed = true;
            }
        }
        if other.start == self.start {
            for caller in &other.callers {
                if !self.callers.contains(caller) {
                    self.callers.push(*caller);
                    changed = true;
                }
            }
        }
        changed
    }

    /// Marks the local a load, store or `iinc` of a subroutine touches, and the second slot of a long or double.
    pub fn uses(&mut self, var: usize, wide: bool) -> Analysed<()> {
        for slot in [Some(var), wide.then_some(var + 1)].into_iter().flatten() {
            *self
                .locals_used
                .get_mut(slot)
                .ok_or(Unanalyzable("Error at instruction: local outside max_locals"))? = true;
        }
        Ok(())
    }

    /// Marks the locals an instruction of the subroutine touches.
    pub fn marks(&mut self, insn: &Insn) -> Analysed<()> {
        match insn.operand {
            Operand::Var(var) => {
                let wide = matches!(insn.opcode, LLOAD | DLOAD | LSTORE | DSTORE);
                self.uses(usize::from(var), wide)
            }
            Operand::Iinc { var, .. } if insn.opcode == IINC => self.uses(usize::from(var), false),
            _ => Ok(()),
        }
    }
}

const FALL_OFF: Unanalyzable = Unanalyzable("Execution can fall off the end of the code");

/// `Analyzer.findSubroutines`: the subroutine of each node, `None` for the nodes of the method body. Fails as ASM
/// does when control can run past the last node. The method body's own marks are dropped at the end, so they carry
/// no locals and cost no allocation per node.
pub(super) fn find(code: &Code, handlers: &[Vec<u32>]) -> Analysed<Vec<Option<Subroutine>>> {
    let max_locals = usize::from(code.max_locals);
    let mut walk = Walk {
        code,
        handlers,
        found: vec![None; code.nodes.len()],
        jsrs: VecDeque::new(),
    };
    walk.follow(0, &Subroutine::new(None, 0, None))?;
    let mut started = HashSet::new();
    while let Some(jsr) = walk.jsrs.pop_front() {
        let Some(Operand::Jump(start)) = code.nodes[jsr as usize].insn().map(|insn| &insn.operand) else {
            continue;
        };
        if started.insert(*start) {
            let subroutine = Subroutine::new(Some(*start), max_locals, Some(jsr));
            walk.follow(*start as usize, &subroutine)?;
        }
    }
    for slot in &mut walk.found {
        if slot.as_ref().is_some_and(|subroutine| subroutine.start.is_none()) {
            *slot = None;
        }
    }
    Ok(walk.found)
}

struct Walk<'c> {
    code: &'c Code,
    handlers: &'c [Vec<u32>],
    found: Vec<Option<Subroutine>>,
    jsrs: VecDeque<u32>,
}

impl Walk<'_> {
    /// `Analyzer.findSubroutine`: gives every node control reaches from `start` without a `jsr` the subroutine, and
    /// collects the `jsr` nodes on the way. A switch's default target is followed first and to the end, as ASM's
    /// recursive call does; the nested list of pending nodes stands in for that recursion.
    fn follow(&mut self, start: usize, subroutine: &Subroutine) -> Analysed<()> {
        let mut pending: Vec<Vec<usize>> = vec![vec![start]];
        while let Some(top) = pending.last_mut() {
            let Some(index) = top.pop() else {
                pending.pop();
                continue;
            };
            let slot = self.found.get_mut(index).ok_or(FALL_OFF)?;
            if slot.is_some() {
                continue;
            }
            *slot = Some(subroutine.clone());
            if let Some(default) = self.next(index, top) {
                pending.push(vec![default]);
            }
        }
        Ok(())
    }

    /// Adds the nodes control goes to from a node, and gives the default target of a switch.
    fn next(&mut self, index: usize, top: &mut Vec<usize>) -> Option<usize> {
        let code = self.code;
        let insn = code.nodes[index].insn();
        let mut default = None;
        match insn.map(|insn| (insn.opcode, &insn.operand)) {
            Some((JSR, _)) => self.jsrs.push_back(index as u32),
            Some((_, Operand::Jump(target))) => top.push(*target as usize),
            Some((_, Operand::Switch(switch))) => {
                default = Some(switch.default as usize);
                top.extend(switch.targets.iter().rev().map(|target| *target as usize));
            }
            _ => {}
        }
        let blocks = self.handlers[index].iter();
        top.extend(blocks.map(|block| code.try_catch[*block as usize].handler as usize));
        let stops = matches!(
            insn.map(|insn| insn.opcode),
            Some(GOTO | RET | TABLESWITCH | LOOKUPSWITCH | IRETURN..=RETURN | ATHROW)
        );
        if !stops {
            top.push(index + 1);
        }
        default
    }
}
