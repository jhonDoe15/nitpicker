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
                for source in origins.identity(Some(operand)).terminals.items() {
                    let source = *source as usize;
                    if flow.is(source, ARRAYLENGTH) {
                        let array = flow.operands(source).first().copied();
                        bounds.push(self.value(frame, array, depth + 1));
                    } else if flow.calls_one_of(source, &["size"]) {
                        bounds.push(self.value(frame, flow.receiver(source), depth + 1));
                    } else if flow.calls_one_of(source, &["hasNext"]) {
                        let made = self.single_call(flow, flow.receiver(source));
                        let of = made.filter(|made| flow.calls_one_of(*made, &["iterator"]));
                        bounds.push(of.map_or(Size::Unknown, |made| self.value(frame, flow.receiver(made), depth + 1)));
                    }
                }
            }
        }
        (!bounds.is_empty()).then(|| Size::all(bounds))
    }

    pub(super) fn runs_through(&self, flow: &MethodFlow, found: &Loop) -> bool {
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
            if !flow.jump(from).is_some_and(|target| target > at) {
                return true;
            }
            loops.iter().any(|found| {
                let ends = found.contains(at) && exits(flow, found).contains(&from);
                ends && depth < 10 && self.looped(frame, found, depth + 1).is_some()
            })
        })
    }
}
