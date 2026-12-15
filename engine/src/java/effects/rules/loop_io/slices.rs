//! The loops that step through slices of a list, giving each slice to the query they run by a `setParameter` of
//! its own: the query then runs once per slice, which is the batching.
use super::LoopIo;
use crate::java::bytecode::code::Operand;
use crate::java::bytecode::code::opcodes::{IADD, ICONST_1, ILOAD, ISTORE};
use crate::java::bytecode::descriptor;
use crate::java::effects::flow::loops::Loop;
use crate::java::effects::flow::method::{MethodFlow, Sources};
use crate::java::effects::flow::origins::Origins;

/// The calls that cut a list into slices, for a `setParameter` that takes one (`split` cuts a string, not a list).
const SLICES: &[&str] = &["subList", "partition", "chunked", "windowed"];
/// The calls that give a list of the slices of a list.
const PARTS: &[&str] = &["partition", "chunked", "windowed"];

impl LoopIo<'_> {
    /// Whether every loop around the call steps through slices of a list and a `setParameter` in it on the query the
    /// call runs takes the slice: a `subList` from a local the loop itself moves by more than one
    /// (`query.setParameter("sought", sought.subList(from, to))`), or the element of a loop over what `partition`,
    /// `chunked` or `windowed` gives. Elements of the slice may feed it from a loop of their own that the call is not
    /// in (a multi-row statement run once per slice); any other element makes it per item, and so does a body the
    /// walk entered per item of something else.
    pub(super) fn chunk_set(&self, flow: &MethodFlow, origins: &Origins<'_>, index: usize) -> bool {
        if self.per_item {
            return false;
        }
        let loops = self.program.loops(flow);
        let query = origins.identity(flow.receiver(index)).terminals;
        let named = |at: usize, names: &[&str]| flow.call(at).is_some_and(|call| names.contains(&&*call.name));
        let sliced = |value: Option<Sources<'_>>| origins.depends_on(value, |at| named(at, SLICES));
        let apart = |at: usize| loops.iter().any(|other| other.contains(at) && !other.contains(index));
        let only_slices = |at: usize| {
            !self.program.element(flow, at)
                || self.part(flow, origins, at)
                || (apart(at) && flow.operands(at).iter().any(|operand| sliced(Some(operand))))
        };
        let steps = |found: &Loop| {
            let strided = |at: usize| {
                named(at, &["subList"])
                    && origins.depends_on(flow.argument(at, 0), |load| self.strides(flow, origins, &loops, found, load))
            };
            let takes = |value: Option<Sources<'_>>| {
                let terminals = origins.identity(value).terminals;
                origins.depends_on(value, strided)
                    || terminals.items().iter().any(|taken| self.part(flow, origins, *taken as usize))
            };
            let sets = |at: usize| {
                let Some(step) = flow.call(at).filter(|step| &*step.name == "setParameter") else { return false };
                let made = origins.identity(flow.receiver(at)).terminals;
                let same = made.items().iter().any(|made| query.contains(*made));
                same && (0..descriptor::argument_count(&step.desc)).any(|position| takes(flow.argument(at, position)))
            };
            (found.start..=found.end).all(only_slices) && (found.start..=found.end).any(sets)
        };
        let mut around = loops.iter().filter(|found| found.contains(index)).peekable();
        around.peek().is_some() && around.all(steps)
    }

    /// Whether the node takes one slice out of what `partition`, `chunked` or `windowed` gave: `get` on that list, or
    /// `next` on an iterator over it.
    fn part(&self, flow: &MethodFlow, origins: &Origins<'_>, at: usize) -> bool {
        let named =
            |made: &u32, names: &[&str]| flow.call(*made as usize).is_some_and(|call| names.contains(&&*call.name));
        let made_by = |value: Option<Sources<'_>>| {
            origins.identity(value).terminals.items().iter().any(|made| named(made, PARTS))
        };
        let iterator = |made: &u32| named(made, &["iterator"]) && made_by(flow.receiver(*made as usize));
        let receiver = flow.receiver(at);
        self.program.element(flow, at)
            && (made_by(receiver) || origins.identity(receiver).terminals.items().iter().any(iterator))
    }

    /// Whether `at` loads an int local that the loop moves by more than one in a step of its own, not in a loop
    /// inside it: `from += 500`, or `from = from + size`.
    fn strides(&self, flow: &MethodFlow, origins: &Origins<'_>, loops: &[Loop], found: &Loop, at: usize) -> bool {
        let Some(slot) = flow.var(at).filter(|_| flow.is(at, ILOAD)) else { return false };
        let own = |next: usize| {
            let inner = loops.iter().filter(|other| other.contains(next)).min_by_key(|other| other.end - other.start);
            inner.is_some_and(|inner| std::ptr::eq(inner, found))
        };
        let one = |made: &u32| flow.is(*made as usize, ICONST_1);
        let adds_one = |sum: &u32| {
            flow.is(*sum as usize, IADD)
                && flow.operands(*sum as usize).iter().any(|operand| {
                    origins.identity(Some(operand)).terminals.items().iter().any(one)
                })
        };
        let moves = |next: usize| match flow.insn(next).map(|insn| &insn.operand) {
            Some(Operand::Iinc { var, by }) => u32::from(*var) == slot && by.unsigned_abs() > 1,
            Some(Operand::Var(var)) => {
                let stored = origins.identity(flow.operands(next).first().copied()).terminals;
                flow.is(next, ISTORE) && u32::from(*var) == slot && !stored.items().iter().any(adds_one)
            }
            _ => false,
        };
        (found.start..=found.end).any(|next| own(next) && moves(next))
    }
}
