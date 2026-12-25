//! A slice that a loop strides through a list with: its start moves by more than one each pass, or to its end.
use super::Repeat;
use crate::java::bytecode::code::Operand;
use crate::java::bytecode::code::opcodes::{GOTO, IADD, ILOAD, ISTORE, JSR};
use crate::java::effects::flow::fixed::int_constant;
use crate::java::effects::flow::method::Sources;

impl Repeat<'_> {
    /// Whether the node is a `subList` from a local the loop moves by more than one each pass: `from += 500`,
    /// `from = from + span` where `span` is the width of the slice, or `from = to` where `to` is its end.
    pub(in super::super) fn strided(&self, at: usize) -> bool {
        let flow = self.flow;
        if !flow.calls_one_of(at, &["subList"]) {
            return false;
        }
        let width = flow.argument(at, 1);
        if self.paged(flow.argument(at, 0), width) {
            return true;
        }
        let reads = |load: usize, slot: u32| flow.is(load, ILOAD) && flow.var(load) == Some(slot);
        let wide = |slot: u32| self.origins.depends_on(width, |load| reads(load, slot));
        self.origins.depends_on(flow.argument(at, 0), |load| {
            let Some(slot) = flow.var(load).filter(|_| flow.is(load, ILOAD)) else {
                return false;
            };
            let Some(step) = self.step(slot) else {
                return false;
            };
            match flow.insn(step).map(|insn| &insn.operand) {
                Some(Operand::Iinc { by, .. }) => *by > 1,
                _ => {
                    let added = self.stored(step).and_then(|sum| self.added(sum, slot));
                    added.is_some_and(|added| added.0 > 1 || added.1.is_some_and(wide))
                        || self.moves_to_end(step, slot, width)
                }
            }
        })
    }

    /// The one node in the loop that changes the local, when it is in no loop inside this one and the loop tests
    /// the local to leave.
    pub(super) fn step(&self, slot: u32) -> Option<usize> {
        let flow = self.flow;
        let changes = |at: &usize| match flow.insn(*at).map(|insn| &insn.operand) {
            Some(Operand::Iinc { var, .. }) => u32::from(*var) == slot,
            Some(Operand::Var(var)) => flow.is(*at, ISTORE) && u32::from(*var) == slot,
            _ => false,
        };
        let mut steps = (self.found.start..=self.found.end).filter(changes);
        let step = steps.next().filter(|step| self.innermost(*step))?;
        let tests = |at: usize| {
            let conditional = flow.jump(at).filter(|_| !flow.is(at, GOTO) && !flow.is(at, JSR));
            let leaves = conditional.is_some_and(|target| !self.found.contains(target) || target == self.found.start);
            let reads = |load: usize| flow.is(load, ILOAD) && flow.var(load) == Some(slot);
            leaves
                && flow
                    .operands(at)
                    .iter()
                    .any(|operand| self.origins.depends_on(Some(operand), reads))
        };
        (steps.next().is_none() && (self.found.start..=self.found.end).any(tests)).then_some(step)
    }

    /// Whether the store puts the end of the slice into its start, and that end is more than one after the start:
    /// `to = Math.min(from + 500, size)`, `from = to`.
    fn moves_to_end(&self, store: usize, slot: u32, end: Option<Sources<'_>>) -> bool {
        let origins = self.origins;
        let made = |value: Option<Sources<'_>>| origins.identity(value).terminals;
        let (moved, ends) = (made(self.flow.operands(store).first().copied()), made(end));
        let several = |at: usize| self.added(at, slot).is_some_and(|(by, span)| by > 1 || span.is_some());
        !ends.is_empty() && moved.items() == ends.items() && origins.depends_on(end, several)
    }

    /// The one value a store puts into its local.
    fn stored(&self, store: usize) -> Option<usize> {
        match self
            .origins
            .identity(self.flow.operands(store).first().copied())
            .terminals
            .items()
        {
            [single] => Some(*single as usize),
            _ => None,
        }
    }

    /// What a sum adds to the local it reads, `local + c`: a constant `c`, or the slot of a local the loop does not
    /// change.
    fn added(&self, sum: usize, slot: u32) -> Option<(i32, Option<u32>)> {
        let flow = self.flow;
        if !flow.is(sum, IADD) {
            return None;
        }
        let operands = flow.operands(sum);
        let [left, right] = operands.as_slice() else {
            return None;
        };
        // The sum's own operands, not their origins: an origin walks a load back to the local's stores.
        let direct = |value: &Sources<'_>| match value {
            [single] => Some(*single as usize),
            _ => None,
        };
        let reads = |value: &Sources<'_>, wanted: u32| {
            direct(value).is_some_and(|load| flow.is(load, ILOAD) && flow.var(load) == Some(wanted))
        };
        let other = if reads(left, slot) {
            right
        } else if reads(right, slot) {
            left
        } else {
            return None;
        };
        let at = direct(other)?;
        if let Some(constant) = int_constant(flow, at) {
            return Some((constant, None));
        }
        let kept = flow
            .var(at)
            .filter(|_| flow.is(at, ILOAD))
            .filter(|other| self.step_any(*other).is_none())?;
        Some((0, Some(kept)))
    }

    /// Any node in the loop that stores into the local.
    fn step_any(&self, slot: u32) -> Option<usize> {
        let flow = self.flow;
        (self.found.start..=self.found.end).find(|at| match flow.insn(*at).map(|insn| &insn.operand) {
            Some(Operand::Iinc { var, .. }) => u32::from(*var) == slot,
            Some(Operand::Var(var)) => flow.is(*at, ISTORE) && u32::from(*var) == slot,
            _ => false,
        })
    }
}
