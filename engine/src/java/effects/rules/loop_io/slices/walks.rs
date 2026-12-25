//! A walk over counted pages: `for (page = 0; page < pages; page++)` whose counter only numbers the page it asks for,
//! `findAll(PageRequest.of(page, 500))`, with everything else the same on every pass.
use super::Repeat;
use crate::java::bytecode::code::Operand;
use crate::java::bytecode::code::opcodes::{ACONST_NULL, ALOAD, ASTORE, GETFIELD, GETSTATIC, ILOAD, ISTORE, LDC};
use crate::java::bytecode::code::opcodes::PUTFIELD;
use crate::java::effects::flow::fixed::int_constant;
use crate::java::effects::flow::method::Sources;

const PAGE_REQUEST: &str = "org/springframework/data/domain/PageRequest";
const PAGEABLE: &str = "org/springframework/data/domain/Pageable";

impl Repeat<'_> {
    /// Whether the call asks for the page the loop counts, and nothing else it takes changes between passes.
    pub(in super::super) fn walks_pages(&self, index: usize) -> bool {
        let Some(call) = self.flow.call(index) else {
            return false;
        };
        let mut paged = None;
        for position in 0..crate::java::bytecode::descriptor::argument_count(&call.desc) {
            let value = self.flow.argument(index, position);
            match self.one(value).and_then(|made| self.requested(made)) {
                Some(counter) => paged = Some(counter),
                None if !self.unchanged(value, 0) => return false,
                None => {}
            }
        }
        paged.is_some_and(|counter| self.bounded(counter) && self.only_numbers_pages(counter))
    }

    /// The counter whose page the node asks for: `PageRequest.of(page, size)` or `ofSize(size).withPage(page)` with a
    /// constant size above one.
    fn requested(&self, at: usize) -> Option<u32> {
        let call = self.flow.call(at)?;
        let owned = |owner: &str| owner == PAGE_REQUEST || owner == PAGEABLE;
        let size = |value: Option<Sources<'_>>| {
            self.one(value).and_then(|size| int_constant(self.flow, size)).is_some_and(|size| size > 1)
        };
        let counter = |value: Option<Sources<'_>>| match value {
            Some([load]) => self.page_number(*load as usize),
            _ => None,
        };
        match &*call.name {
            "of" if &*call.owner == PAGE_REQUEST && size(self.flow.argument(at, 1)) => {
                counter(self.flow.argument(at, 0))
            }
            "withPage" if owned(&call.owner) => {
                let made = self.one(self.flow.receiver(at))?;
                let sized = self.flow.call(made).is_some_and(|made| &*made.name == "ofSize" && owned(&made.owner));
                (sized && size(self.flow.argument(made, 0))).then(|| counter(self.flow.argument(at, 0)))?
            }
            _ => None,
        }
    }

    /// The slot of the local the node loads, when the loop raises it by one each pass.
    fn page_number(&self, at: usize) -> Option<u32> {
        let slot = self.flow.var(at).filter(|_| self.flow.is(at, ILOAD))?;
        let step = self.step(slot)?;
        matches!(self.flow.insn(step).map(|insn| &insn.operand), Some(Operand::Iinc { by: 1, .. })).then_some(slot)
    }

    /// Whether the loop compares the counter with a value that does not change in it.
    fn bounded(&self, counter: u32) -> bool {
        (self.found.start..=self.found.end).any(|at| {
            let operands = self.flow.operands(at);
            let [left, right] = operands.as_slice() else {
                return false;
            };
            let counts = |value: &Sources<'_>| {
                matches!(value, [load] if self.page_number(*load as usize) == Some(counter))
            };
            self.flow.jump(at).is_some()
                && ((counts(left) && self.unchanged(Some(right), 0))
                    || (counts(right) && self.unchanged(Some(left), 0)))
        })
    }

    /// Whether every read of the counter in the loop numbers a page or tests the bound.
    fn only_numbers_pages(&self, counter: u32) -> bool {
        let range = || self.found.start..=self.found.end;
        let reads = |at: &usize| self.flow.is(*at, ILOAD) && self.flow.var(*at) == Some(counter);
        range().filter(reads).all(|load| {
            range().all(|at| {
                let taken = self.flow.operands(at).iter().any(|operand| operand.contains(&(load as u32)));
                !taken || self.flow.jump(at).is_some() || self.requested(at) == Some(counter)
            })
        })
    }

    /// Whether the value is the same on every pass: made outside the loop, a constant, or a local or field the loop
    /// does not write.
    fn unchanged(&self, value: Option<Sources<'_>>, depth: usize) -> bool {
        let flow = self.flow;
        let loads = |at: usize| (ILOAD..=ALOAD).any(|opcode| flow.is(at, opcode));
        let rewritten = |at: usize| loads(at) && flow.var(at).is_some_and(|slot| self.written(slot));
        if value.into_iter().flatten().any(|at| rewritten(*at as usize)) {
            return false;
        }
        self.origins.identity(value).terminals.items().iter().all(|at| {
            let at = *at as usize;
            if !self.found.contains(at) || int_constant(flow, at).is_some() {
                return true;
            }
            if flow.is(at, LDC) || flow.is(at, ACONST_NULL) {
                return true;
            }
            let read = flow.is(at, GETFIELD) || flow.is(at, GETSTATIC);
            let stored = |name: &str| {
                (self.found.start..=self.found.end)
                    .any(|put| flow.is(put, PUTFIELD) && flow.field(put).is_some_and(|field| &*field.name == name))
            };
            read && depth < 3
                && flow.field(at).is_some_and(|field| !stored(&field.name))
                && flow.operands(at).iter().all(|receiver| self.unchanged(Some(receiver), depth + 1))
        })
    }

    fn written(&self, slot: u32) -> bool {
        (self.found.start..=self.found.end).any(|at| match self.flow.insn(at).map(|insn| &insn.operand) {
            Some(Operand::Iinc { var, .. }) => u32::from(*var) == slot,
            Some(Operand::Var(var)) => {
                u32::from(*var) == slot && (ISTORE..=ASTORE).any(|opcode| self.flow.is(at, opcode))
            }
            _ => false,
        })
    }
}
