//! `flow/Loop.java`: a backward jump makes the nodes from its target to itself a loop. A loop is a paging loop
//! when a condition that leaves it depends on I/O done inside it by a call that takes no element of the loop other
//! than one out of that call's own result (the last row of the page as the next cursor); and it has retry attempts
//! where a `try` inside it leaves the loop on success and comes back to it from the handler. A loop is over a fixed
//! collection when every element it takes comes from one the code fixes and every exit tests a bound of one (its
//! `hasNext`, `size` or `length`; `flow::fixed`): a loop that runs until data says so is not fixed, whatever it
//! reads.
use super::method::MethodFlow;
use super::origins::Origins;
use super::reach::leaving;
use crate::java::bytecode::code::opcodes::{
    GOTO, IRETURN, JSR, LOOKUPSWITCH, PUTFIELD, PUTSTATIC, RETURN, TABLESWITCH,
};
use crate::java::context::lifecycle::{ATOMIC_FLAG, STOP_SIGNALS, signal_owner, worker_body};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq)]
pub struct Loop {
    pub start: usize,
    pub end: usize,
    pub paging: bool,
    /// Node ranges `[from, to)` of the retry attempts.
    pub attempts: Vec<(usize, usize)>,
    pub fixed: bool,
    /// The loop runs for the life of the worker whose body it is: the method is a worker body
    /// (`context::lifecycle::worker_body`) and every exit of the loop tests a stop signal (a boolean field, or a
    /// call of `context::lifecycle::STOP_SIGNALS`), or the loop has no conditional exit.
    pub polling: bool,
    /// Whether each node from `start` on is in a branch that always leaves the loop (`flow::reach::leaving`); empty
    /// when none is.
    leaving: Vec<bool>,
}

impl Loop {
    pub fn contains(&self, index: usize) -> bool {
        index >= self.start && index <= self.end
    }

    /// Whether the node can run once per pass: it is in the loop, and not in a branch that always leaves it (#5831).
    pub fn repeats(&self, index: usize) -> bool {
        self.contains(index) && !self.leaving.get(index - self.start).copied().unwrap_or(false)
    }

    pub fn attempt(&self, index: usize) -> bool {
        self.attempts.iter().any(|(from, to)| index >= *from && index < *to)
    }
}

struct Region<'a> {
    flow: &'a MethodFlow,
    start: usize,
    end: usize,
}

fn returns(opcode: i32) -> bool {
    (i32::from(IRETURN)..=i32::from(RETURN)).contains(&opcode)
}

/// `Loop.real`: the first instruction at or after `from`.
pub fn real(flow: &MethodFlow, from: usize) -> Option<usize> {
    (from..flow.len()).find(|index| flow.opcode(*index) >= 0)
}

impl Region<'_> {
    fn inside(&self, index: usize) -> bool {
        index >= self.start && index <= self.end
    }

    fn leaves(&self, successor: usize) -> bool {
        if !self.inside(successor) {
            return true;
        }
        let Some(next) = real(self.flow, successor) else {
            return true;
        };
        if returns(self.flow.opcode(next)) {
            return true;
        }
        self.flow.is(next, GOTO) && self.flow.jump(next).is_some_and(|target| !self.inside(target))
    }

    fn exits(&self, index: usize) -> bool {
        self.flow.jump(index).is_some_and(|target| self.leaves(target)) || self.leaves(index + 1)
    }

    fn conditional(&self, index: usize) -> bool {
        self.flow.jump(index).is_some() && !self.flow.is(index, GOTO) && !self.flow.is(index, JSR)
    }

    fn paging(&self, io: &dyn Fn(usize) -> bool, element: &dyn Fn(usize) -> bool) -> bool {
        if !self.flow.analyzed() {
            return false;
        }
        let origins = Origins::new(self.flow);
        let from = |call: usize, at: usize| {
            self.flow
                .operands(at)
                .iter()
                .any(|operand| origins.depends_on(Some(operand), |source| source == call))
        };
        let other_element = |call: usize, at: usize| self.inside(at) && element(at) && !from(call, at);
        let takes_other = |call: usize| {
            let operands = self.flow.operands(call);
            operands
                .iter()
                .any(|operand| origins.depends_on(Some(operand), |at| other_element(call, at)))
        };
        let inside = |index: usize| self.inside(index) && io(index) && !takes_other(index);
        for index in self.start..=self.end {
            if !self.conditional(index) || !self.exits(index) {
                continue;
            }
            if self
                .flow
                .operands(index)
                .iter()
                .any(|operand| origins.depends_on(Some(operand), inside))
            {
                return true;
            }
        }
        false
    }

    /// Whether the loop takes elements, each from a collection the code fixes, and leaves only on a bound of one.
    fn fixed(&self, tests: [&dyn Fn(usize) -> bool; 3]) -> bool {
        let [element, fixed, bound] = tests;
        let mut taken = (self.start..=self.end).filter(|index| element(*index)).peekable();
        let exit = |index: &usize| self.conditional(*index) && self.exits(*index);
        let mut exits = (self.start..=self.end).filter(exit).peekable();
        taken.peek().is_some() && taken.all(fixed) && exits.peek().is_some() && exits.all(bound)
    }

    /// Whether every conditional exit tests only a stop signal: a boolean field the loop does not write, or a JDK
    /// stop-signal call; a loop that switches is not read.
    fn polls(&self) -> bool {
        let range = || self.start..=self.end;
        let written = |name: &str| {
            range().any(|index| {
                [PUTFIELD, PUTSTATIC].map(i32::from).contains(&self.flow.opcode(index))
                    && self.flow.field(index).is_some_and(|field| &*field.name == name)
            })
        };
        let flag = ATOMIC_FLAG.replace('.', "/");
        let signal = |producer: u32| {
            let at = producer as usize;
            self.flow
                .field(at)
                .is_some_and(|field| &*field.desc == "Z" && !written(&field.name))
                || self.flow.call(at).is_some_and(|call| {
                    &*call.desc == "()Z"
                        && ((STOP_SIGNALS.contains(&&*call.name) && signal_owner(&call.owner))
                            || (&*call.name == "get" && *call.owner == *flag))
                })
        };
        let switches = range().any(|index| {
            [TABLESWITCH, LOOKUPSWITCH]
                .map(i32::from)
                .contains(&self.flow.opcode(index))
        });
        !switches
            && range()
                .filter(|index| self.conditional(*index) && self.exits(*index))
                .all(|index| {
                    let operands = self.flow.operands(index);
                    !operands.is_empty()
                        && operands
                            .iter()
                            .all(|operand| !operand.is_empty() && operand.iter().all(|at| signal(*at)))
                })
    }

    fn leaves_on_success(&self, from: usize, to: usize) -> bool {
        for index in from..to.min(self.flow.len()) {
            if returns(self.flow.opcode(index)) || self.flow.jump(index).is_some_and(|target| !self.inside(target)) {
                return true;
            }
        }
        real(self.flow, to).is_some_and(|after| self.leaves(after))
    }

    fn attempts(&self) -> Vec<(usize, usize)> {
        let mut found = Vec::new();
        for block in self.flow.def().code.as_ref().map_or(&[][..], |code| &code.try_catch) {
            let (from, to, handler) = (block.start as usize, block.end as usize, block.handler as usize);
            if block.kind.is_none() || from < self.start || to > self.end + 1 || !self.inside(handler) {
                continue;
            }
            if self.leaves_on_success(from, to) {
                found.push((from, to));
            }
        }
        found
    }
}

/// `Loop.find`: the loops of a method, by start. `fixed` tells whether an element node takes from a fixed collection,
/// `bound` whether a conditional exit tests the bound of one.
pub fn find(flow: &MethodFlow, tests: [&dyn Fn(usize) -> bool; 4]) -> Vec<Loop> {
    let [io, element, fixed, bound] = tests;
    let mut regions: BTreeMap<usize, usize> = BTreeMap::new();
    for index in 0..flow.len() {
        if let Some(target) = flow.jump(index).filter(|target| *target <= index) {
            let end = regions.entry(target).or_insert(index);
            *end = (*end).max(index);
        }
    }
    let found = |(start, end): (&usize, &usize)| {
        let region = Region {
            flow,
            start: *start,
            end: *end,
        };
        let (paging, attempts) = (region.paging(io, element), region.attempts());
        let polling = worker_body(&flow.def().name, &*flow.def().desc == "()V") && flow.analyzed() && region.polls();
        let (fixed, leaving) = (region.fixed([element, fixed, bound]), leaving(flow, *start, *end));
        Loop {
            start: *start,
            end: *end,
            paging,
            attempts,
            fixed,
            polling,
            leaving,
        }
    };
    regions.iter().map(found).collect()
}
