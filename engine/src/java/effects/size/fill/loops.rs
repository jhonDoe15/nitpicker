use crate::java::bytecode::code::opcodes::{ARRAYLENGTH, GOTO, ICONST_0, IRETURN, LOOKUPSWITCH, RETURN, TABLESWITCH};
use crate::java::effects::flow::loops::Loop;
use crate::java::effects::flow::method::{MethodFlow, Sources};
use crate::java::effects::flow::origins::Origins;
use crate::java::effects::size::{Frame, Size, Sizes};

fn exits(flow: &MethodFlow, found: &Loop) -> Vec<usize> {
    let leaves = |at: &usize| {
        let target = flow.jump(*at);
        !flow.is(*at, GOTO) && target.is_some_and(|target| target > found.end || target < found.start)
    };
    (found.start..=found.end).filter(leaves).collect()
}

fn bound(flow: &MethodFlow, at: u32) -> bool {
    let at = at as usize;
    flow.is(at, ARRAYLENGTH) || flow.calls_one_of(at, &["size", "hasNext"])
}

fn is_bound(flow: &MethodFlow, origins: &Origins<'_>, operand: Sources<'_>) -> bool {
    let terminals = origins.identity(Some(operand)).terminals;
    !terminals.is_empty() && terminals.items().iter().all(|at| bound(flow, *at))
}

impl Sizes<'_> {
    pub(in crate::java::effects::size) fn looped(&self, frame: &Frame<'_>, found: &Loop, depth: usize) -> Option<Size> {
        let flow = &frame.flow;
        let origins = Origins::new(flow);
        let mut bounds = Vec::new();
        for at in exits(flow, found) {
            for operand in flow.operands(at) {
                let sources = origins.identity(Some(operand)).terminals;
                let sources = sources.items().iter().map(|source| *source as usize);
                bounds.extend(sources.filter_map(|source| self.bound(frame, source, depth)));
            }
        }
        (!bounds.is_empty()).then(|| Size::all(bounds))
    }

    /// The size of what a loop condition asks for its length, its size or its next element.
    fn bound(&self, frame: &Frame<'_>, source: usize, depth: usize) -> Option<Size> {
        let flow = &frame.flow;
        let asked = if flow.is(source, ARRAYLENGTH) {
            flow.operands(source).first().copied()
        } else if flow.calls_one_of(source, &["size"]) {
            flow.receiver(source)
        } else if flow.calls_one_of(source, &["hasNext"]) {
            let made = Self::single_call(flow, flow.receiver(source));
            let Some(made) = made.filter(|made| flow.calls_one_of(*made, &["iterator"])) else {
                return Some(Size::Unknown);
            };
            flow.receiver(made)
        } else {
            return None;
        };
        Some(self.value(frame, asked, depth + 1))
    }

    pub(super) fn runs_through(flow: &MethodFlow, found: &Loop) -> bool {
        let origins = Origins::new(flow);
        let cut = (found.start..=found.end).any(|at| {
            let breaks = flow.is(at, GOTO) && flow.jump(at).is_some_and(|target| target > found.end);
            breaks || (i32::from(IRETURN)..=i32::from(RETURN)).contains(&flow.opcode(at))
        });
        let from_start = |operand: Sources<'_>| {
            let terminals = origins.identity(Some(operand)).terminals;
            terminals.items().iter().all(|at| flow.is(*at as usize, ICONST_0))
        };
        !cut && exits(flow, found).into_iter().all(|at| {
            let operands = flow.operands(at);
            operands.iter().any(|operand| is_bound(flow, &origins, operand))
                && operands
                    .iter()
                    .all(|operand| is_bound(flow, &origins, operand) || from_start(operand))
        })
    }

    pub(super) fn always(&self, frame: &Frame<'_>, at: usize, depth: usize) -> bool {
        let flow = &frame.flow;
        let loops = self.program.loops(flow);
        let skips_round = |from: usize, target: usize| {
            loops
                .iter()
                .any(|found| found.contains(at) && from >= found.start && target <= found.start)
        };
        (0..at).all(|from| {
            if flow.is(from, TABLESWITCH) || flow.is(from, LOOKUPSWITCH) {
                return false;
            }
            if flow.jump(from).is_some_and(|target| skips_round(from, target)) {
                return false;
            }
            if flow.jump(from).is_none_or(|target| target <= at) {
                return true;
            }
            loops.iter().any(|found| {
                let ends = found.contains(at) && exits(flow, found).contains(&from);
                ends && depth < 10 && self.looped(frame, found, depth + 1).is_some()
            })
        })
    }
}
