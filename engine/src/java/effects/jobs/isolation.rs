//! `jobs/Isolation.java`: whether a failed item stops a job's loop, or a `try` around it lets the loop go on.
use crate::java::bytecode::code::opcodes::{ATHROW, GOTO, IRETURN, RETURN};
use crate::java::effects::flow::loops::Loop;
use crate::java::effects::flow::method::MethodFlow;
use crate::java::effects::flow::program::{self, Program};
use crate::java::effects::kinds::summaries::Summaries;
use crate::java::effects::kinds::table::{DATABASE, REMOTE};
use crate::java::effects::kinds::targets::Call;
use std::rc::Rc;

pub struct Isolation<'a> {
    program: &'a Program,
    summaries: &'a Summaries,
}

/// `Isolation.continues`: whether the handler goes on with the loop (or, without a loop, returns).
fn continues(flow: &MethodFlow, handler: usize, found: Option<&Loop>) -> bool {
    for index in handler..flow.len() {
        let opcode = flow.opcode(index);
        if opcode == i32::from(ATHROW) {
            return false;
        }
        if (i32::from(IRETURN)..=i32::from(RETURN)).contains(&opcode) {
            return found.is_none();
        }
        if opcode == i32::from(GOTO) {
            return found.is_none_or(|found| flow.jump(index).is_some_and(|target| target <= found.end));
        }
    }
    true
}

/// `Isolation.covered`: whether a `try` with a typed handler around the node lets the loop go on.
fn covered(flow: &MethodFlow, index: usize, found: Option<&Loop>) -> bool {
    let blocks = flow.def().code.as_ref().map_or(&[][..], |code| &code.try_catch);
    blocks.iter().any(|block| {
        let (from, to, handler) = (block.start as usize, block.end as usize, block.handler as usize);
        let inside = found.is_none_or(|found| handler >= found.start && handler <= found.end);
        block.kind.is_some() && index >= from && index < to && inside && continues(flow, handler, found)
    })
}

impl<'a> Isolation<'a> {
    pub fn new(program: &'a Program, summaries: &'a Summaries) -> Isolation<'a> {
        Isolation { program, summaries }
    }

    pub fn isolated(&self, flow: &MethodFlow, index: usize) -> bool {
        let loops = self.program.loops(flow);
        let mut innermost: Option<&Loop> = None;
        for found in loops.iter() {
            let tighter = innermost.is_none_or(|known| found.end - found.start < known.end - known.start);
            if found.contains(index) && tighter {
                innermost = Some(found);
            }
        }
        covered(flow, index, innermost)
    }

    /// Whether the helper a call runs catches the failure of its own database or remote call.
    pub fn swallows(&self, owner: &str, name: &str, desc: &str) -> bool {
        let Some((node, method)) = self.program.declaration(owner, name, desc) else {
            return false;
        };
        if program::is_abstract(node.method(method)) {
            return false;
        }
        let helper = self.program.flow(&node, method);
        (0..helper.len()).any(|index| self.io(&helper, index) && covered(&helper, index, None))
    }

    fn io(&self, flow: &Rc<MethodFlow>, index: usize) -> bool {
        let Some(call) = flow.call(index) else { return false };
        let kinds = self.summaries.at(
            self.program,
            &Call {
                flow: flow.clone(),
                index,
                target: call.clone(),
            },
        );
        kinds.contains(DATABASE) || kinds.contains(REMOTE)
    }
}
