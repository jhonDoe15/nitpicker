//! The paths from a node to the end of the method, with what is known about the values on them.
mod helpers;

use super::super::failures::exceptions::Exc;
use super::super::tx::targets::Bodies;
use super::calls::{Calls, Outcome};
use super::effects::Effects;
use super::values::{self, Locals, Value};
use crate::java::bytecode::code::Operand;
use crate::java::bytecode::code::opcodes::{ATHROW, GOTO, IRETURN, JSR, RETURN};
use crate::java::effects::flow::method::MethodFlow;
use crate::java::effects::flow::origins::Origins;
use crate::java::effects::flow::program::Program;
use std::cell::Cell;
use std::collections::HashSet;
use std::rc::Rc;

/// After so many nodes the walk forgets the values, and later it stops and takes the method as ending in a throw.
const EXACT: usize = 20_000;
const MOST: usize = 100_000;

pub struct Paths<'a> {
    pub program: &'a Program,
    pub calls: Calls<'a>,
    /// How many helpers deep the walk is.
    depth: Cell<usize>,
}

#[derive(Default, Clone)]
pub struct Ends {
    /// What the method returns.
    pub returns: Vec<Value>,
    /// The nodes that throw.
    pub throws: Vec<usize>,
}

/// Where a walk begins: the node, the locals before it and the values on the stack, by the node that made them.
pub struct Start {
    pub at: usize,
    pub locals: Locals,
    pub made: Vec<(u32, Value)>,
}

pub(super) fn read(made: &[(u32, Value)], source: u32) -> Value {
    made.iter()
        .rev()
        .find(|(node, _)| *node == source)
        .map_or(Value::Unknown, |(_, value)| *value)
}

fn add<T: PartialEq>(found: &mut Vec<T>, item: T) {
    if !found.contains(&item) {
        found.push(item);
    }
}

/// Whether the test compares the class of an object, as `e.getClass() == Other.class` does.
fn asks_class(flow: &MethodFlow, at: usize) -> bool {
    let origins = Origins::new(flow);
    let asks = |node: usize| flow.calls_one_of(node, &["getClass", "isInstance"]);
    flow.operands(at)
        .iter()
        .any(|operand| origins.depends_on(Some(operand), asks))
}

impl<'a> Paths<'a> {
    pub fn new(program: &'a Program, bodies: Rc<Bodies<'a>>) -> Paths<'a> {
        Paths {
            program,
            calls: Calls::new(program, bodies),
            depth: Cell::new(0),
        }
    }

    /// The call at the node as this path sees it.
    fn throws(&self, flow: &MethodFlow, at: usize, effects: &Effects, made: &[(u32, Value)]) -> Outcome {
        let by_helper = || self.helper_throws(flow, at, effects, made);
        match self.calls.outcome(flow, at) {
            Outcome::Checks => {
                let first = flow.operands(at).first().copied().unwrap_or_default();
                let value = if let [source] = first {
                    read(made, *source)
                } else {
                    Value::Unknown
                };
                let named = |names: &[&str]| flow.calls_one_of(at, names);
                let sure = (named(&["requireNonNull"]) && value == Value::Null)
                    || (named(&["get", "orElseThrow"]) && value == Value::Empty)
                    || (named(&["isTrue", "state", "checkArgument", "checkState"]) && value == Value::Int(0));
                let fine = (named(&["requireNonNull"]) && matches!(value, Value::Object | Value::Caught))
                    || (named(&["ifPresent"]) && value == Value::Empty);
                let shown = || {
                    if effects.holds(at) {
                        self.calls.unknown_function(flow, at)
                            || effects.hands_over(self.program, flow, at)
                            || by_helper()
                    } else {
                        effects.show_at(self.program, flow, at) || by_helper()
                    }
                };
                if sure || (!fine && shown()) {
                    Outcome::Throws
                } else {
                    Outcome::Passes
                }
            }
            Outcome::Passes if by_helper() => Outcome::Throws,
            found => found,
        }
    }

    /// Whether only some of the ways on from the test lead to a return.
    pub(super) fn one_side_throws(&self, flow: &MethodFlow, at: usize) -> bool {
        let returning = self.calls.returning(flow);
        let mut sides = values::onward(flow, at)
            .into_iter()
            .map(|side| returning.get(side) == Some(&true));
        let first = sides.next();
        sides.any(|side| Some(side) != first)
    }

    /// The nodes to go on with after a test that no value decides: the side that goes on is left out when the other
    /// side always throws and the test shows the failure, or asks for a class the failure is not known to have.
    fn undecided(&self, flow: &MethodFlow, at: usize, effects: &Effects) -> Vec<usize> {
        let sides = values::onward(flow, at);
        let returning = self.calls.returning(flow);
        let goes_on = |side: &usize| returning.get(*side).copied().unwrap_or(false);
        let shows = || !effects.holds(at) && effects.show_at(self.program, flow, at);
        if self.one_side_throws(flow, at) && (asks_class(flow, at) || shows()) {
            return sides.into_iter().filter(|side| !goes_on(side)).collect();
        }
        sides
    }

    pub fn ends(&self, flow: &MethodFlow, start: Start, effects: &Effects, exc: Option<&Exc>) -> Ends {
        let mut found = Ends::default();
        let mut seen = HashSet::new();
        let mut steps = 0;
        let mut stack = vec![(start.at, start.locals, start.made)];
        while let Some((at, mut locals, mut made)) = stack.pop() {
            steps += 1;
            if steps > MOST {
                return Ends {
                    returns: Vec::new(),
                    throws: found.throws,
                };
            }
            if at >= flow.len() {
                continue;
            }
            if steps > EXACT {
                locals = values::unknown(flow);
                made.clear();
            }
            if flow.insn(at).is_none() {
                if flow.stack_empty(at) {
                    made.clear();
                }
                if seen.insert((at, locals.clone(), made.clone())) {
                    stack.push((at + 1, locals, made));
                }
                continue;
            }
            let Some(next) = self.next(flow, at, effects, &made, &mut found) else {
                continue;
            };
            let known = |source: u32| read(&made, source);
            let value = if flow.calls_one_of(at, &["isRollbackOnly"]) {
                Value::Int(1)
            } else {
                values::made(self.program, flow, at, &locals, &known, exc)
            };
            values::stored(flow, at, &mut locals, &known);
            made.retain(|(node, _)| *node != at as u32);
            if value != Value::Unknown {
                made.push((at as u32, value));
            }
            for side in next {
                stack.push((side, locals.clone(), made.clone()));
            }
        }
        found
    }

    /// Where the path goes on after an instruction; nothing when it ends there, which `found` then notes.
    fn next(
        &self,
        flow: &MethodFlow,
        at: usize,
        effects: &Effects,
        made: &[(u32, Value)],
        found: &mut Ends,
    ) -> Option<Vec<usize>> {
        let insn = flow.insn(at)?;
        let outcome = self.throws(flow, at, effects, made);
        if matches!(outcome, Outcome::RollsBack) {
            return None;
        }
        if matches!(outcome, Outcome::Throws) || insn.opcode == ATHROW {
            add(&mut found.throws, at);
            return None;
        }
        let known = |source: u32| read(made, source);
        if (IRETURN..=RETURN).contains(&insn.opcode) {
            let value = match flow.operands(at).first() {
                Some([source]) => known(*source),
                _ => Value::Unknown,
            };
            add(&mut found.returns, value);
            return None;
        }
        let chosen = match &insn.operand {
            Operand::Jump(target) if insn.opcode != GOTO && insn.opcode != JSR => {
                values::jumps(flow, at, &known).map(|is_taken| if is_taken { *target as usize } else { at + 1 })
            }
            Operand::Switch(switch) => values::chosen(flow, at, switch, &known),
            _ => return Some(values::onward(flow, at)),
        };
        Some(chosen.map_or_else(|| self.undecided(flow, at, effects), |place| vec![place]))
    }
}
