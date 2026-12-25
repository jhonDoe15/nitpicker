//! A slice whose start is the loop's counter times a page size above one, `subList(page * 500, ...)`, and whose end
//! lies one page further.
use super::Repeat;
use crate::java::bytecode::code::Operand;
use crate::java::bytecode::code::opcodes::{IADD, ILOAD, IMUL};
use crate::java::effects::flow::fixed::int_constant;
use crate::java::effects::flow::method::Sources;

/// What a page size is: a constant above one, or a local the loop does not change.
#[derive(Clone, Copy, PartialEq)]
enum Size {
    Constant(i32),
    Local(u32),
}

impl Repeat<'_> {
    /// Whether the slice runs from `page * size` to `(page + 1) * size` or `page * size + size`, also when the end
    /// is cut to the length of the list with `Math.min`.
    pub(super) fn paged(&self, start: Option<Sources<'_>>, end: Option<Sources<'_>>) -> bool {
        let Some(start) = self.one(start) else {
            return false;
        };
        let Some((page, size)) = self.product(start) else {
            return false;
        };
        let Some(end) = self.one(end) else {
            return false;
        };
        let flow = self.flow;
        let shortened = flow.calls_one_of(end, &["min"]);
        let ends: Vec<usize> = if shortened {
            (0..2).filter_map(|position| self.one(flow.argument(end, position))).collect()
        } else {
            vec![end]
        };
        ends.into_iter().any(|end| {
            let next_page = |(factor, other): (usize, usize)| {
                self.size(other) == Some(size) && self.sum(factor).is_some_and(|sum| self.next(sum, page))
            };
            let one_further = |(left, right): (usize, usize)| {
                self.size(right) == Some(size) && (left == start || self.product(left) == Some((page, size)))
            };
            self.pairs(end, IMUL).into_iter().any(next_page) || self.pairs(end, IADD).into_iter().any(one_further)
        })
    }

    /// The one node a value comes from, through the locals it passed.
    fn one(&self, value: Option<Sources<'_>>) -> Option<usize> {
        match self.origins.identity(value).terminals.items() {
            [single] => Some(*single as usize),
            _ => None,
        }
    }

    /// The operands of a node with the given opcode, in both orders.
    fn pairs(&self, at: usize, opcode: u8) -> Vec<(usize, usize)> {
        if !self.flow.is(at, opcode) {
            return Vec::new();
        }
        let operands = self.flow.operands(at);
        let [left, right] = operands.as_slice() else {
            return Vec::new();
        };
        // The counter is read by its load, so that its origins do not lead back to its first value.
        let node = |value: &Sources<'_>| match value {
            [single] if self.counter(*single as usize).is_some() => Some(*single as usize),
            _ => self.one(Some(value)),
        };
        match (node(left), node(right)) {
            (Some(left), Some(right)) => vec![(left, right), (right, left)],
            _ => Vec::new(),
        }
    }

    /// `page * size`: the counter's slot and the page size.
    fn product(&self, at: usize) -> Option<(u32, Size)> {
        self.pairs(at, IMUL).into_iter().find_map(|(page, size)| Some((self.counter(page)?, self.size(size)?)))
    }

    fn sum(&self, at: usize) -> Option<usize> {
        self.flow.is(at, IADD).then_some(at)
    }

    /// Whether the sum is the counter plus one.
    fn next(&self, sum: usize, page: u32) -> bool {
        let one = |at: usize| int_constant(self.flow, at) == Some(1);
        self.pairs(sum, IADD).into_iter().any(|(load, step)| self.counter(load) == Some(page) && one(step))
    }

    /// The slot of the local the node loads, when the loop counts with it.
    fn counter(&self, at: usize) -> Option<u32> {
        let flow = self.flow;
        let slot = flow.var(at).filter(|_| flow.is(at, ILOAD))?;
        let step = self.step(slot)?;
        matches!(flow.insn(step).map(|insn| &insn.operand), Some(Operand::Iinc { by: 1, .. })).then_some(slot)
    }

    fn size(&self, at: usize) -> Option<Size> {
        let flow = self.flow;
        if let Some(constant) = int_constant(flow, at) {
            return (constant > 1).then_some(Size::Constant(constant));
        }
        let slot = flow.var(at).filter(|_| flow.is(at, ILOAD))?;
        self.step_any(slot).is_none().then_some(Size::Local(slot))
    }
}
