//! The paths from a node to the end of the method, with what is known about the values on them.
use super::super::failures::exceptions::Exc;
use super::calls::{Calls, Outcome};
use super::effects::{Changed, Effects};
use super::values::{self, Locals, Value};
use crate::java::bytecode::class::ACC_STATIC;
use crate::java::bytecode::code::Operand;
use crate::java::bytecode::code::opcodes::*;
use crate::java::effects::flow::method::MethodFlow;
use crate::java::effects::flow::origins::Origins;
use crate::java::effects::flow::program::Program;
use std::collections::HashSet;

/// After so many nodes the walk forgets the values, and later it stops and takes the method as ending in a throw.
const EXACT: usize = 20_000;
const MOST: usize = 100_000;
/// How far a method of an object is followed into others of the same object.
const OBJECT: usize = 3;

pub struct Paths<'a> {
    pub program: &'a Program,
    pub calls: Calls<'a>,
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

fn read(made: &[(u32, Value)], source: u32) -> Value {
    made.iter().rev().find(|(node, _)| *node == source).map_or(Value::Unknown, |(_, value)| *value)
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
    flow.operands(at).iter().any(|operand| origins.depends_on(Some(operand), asks))
}

impl<'a> Paths<'a> {
    pub fn new(program: &'a Program) -> Paths<'a> {
        Paths { program, calls: Calls::new(program) }
    }

    /// The call at the node as this path sees it.
    fn throws(&self, flow: &MethodFlow, at: usize, effects: &Effects, made: &[(u32, Value)]) -> Outcome {
        let by_object = || !effects.holds(at) && self.object_throws(flow, at, &effects.changed.of_the_object(), 0);
        match self.calls.outcome(flow, at) {
            Outcome::Checks => {
                let first = flow.operands(at).first().copied().unwrap_or_default();
                let value = if let [source] = first { read(made, *source) } else { Value::Unknown };
                let named = |names: &[&str]| flow.calls_one_of(at, names);
                let sure = (named(&["requireNonNull"]) && value == Value::Null)
                    || (named(&["get", "orElseThrow"]) && value == Value::Empty)
                    || (named(&["isTrue", "state", "checkArgument", "checkState"]) && value == Value::Int(0));
                let fine = (named(&["requireNonNull"]) && matches!(value, Value::Object | Value::Caught))
                    || (named(&["ifPresent"]) && value == Value::Empty);
                let shown = || match effects.holds(at) {
                    true => effects.hands_over(self.program, flow, at),
                    false => effects.show_at(self.program, flow, at) || by_object(),
                };
                if sure || (!fine && shown()) { Outcome::Throws } else { Outcome::Passes }
            }
            Outcome::Passes if by_object() => Outcome::Throws,
            found => found,
        }
    }

    /// Whether the method the call runs throws when one of these fields of its object shows the failure, as the last
    /// step of an object that collects failures does.
    fn object_throws(&self, flow: &MethodFlow, at: usize, changed: &Changed, depth: usize) -> bool {
        let Some(call) = flow.call(at).filter(|_| !changed.is_empty() && depth < OBJECT) else { return false };
        let Some((owner, method)) = self.program.declaration(&call.owner, &call.name, &call.desc) else { return false };
        let body = self.program.flow(&owner, method);
        if !body.analyzed() || body.def().access & ACC_STATIC != 0 {
            return false;
        }
        let effects = Effects::of_object(&body, changed.clone());
        let own = |node: usize| Origins::new(&body).identity(body.receiver(node)).parameters.contains(0);
        (0..body.len()).any(|node| match body.insn(node).map(|insn| &insn.operand) {
            Some(Operand::Jump(_) | Operand::Switch(_)) => {
                self.one_side_throws(&body, node) && effects.show_at(self.program, &body, node)
            }
            Some(Operand::Method(_)) => {
                let checks = self.calls.outcome(&body, node) == Outcome::Checks;
                (checks && effects.show_at(self.program, &body, node))
                    || (own(node) && self.object_throws(&body, node, changed, depth + 1))
            }
            _ => false,
        })
    }

    /// Whether only some of the ways on from the test lead to a return.
    fn one_side_throws(&self, flow: &MethodFlow, at: usize) -> bool {
        let returning = self.calls.returning(flow);
        let mut sides = values::onward(flow, at).into_iter().map(|side| returning.get(side) == Some(&true));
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
                return Ends { returns: Vec::new(), throws: found.throws };
            }
            if at >= flow.len() {
                continue;
            }
            if steps > EXACT {
                locals = values::unknown(flow);
                made.clear();
            }
            let Some(insn) = flow.insn(at) else {
                if flow.stack_empty(at) {
                    made.clear();
                }
                if seen.insert((at, locals.clone(), made.clone())) {
                    stack.push((at + 1, locals, made));
                }
                continue;
            };
            match self.throws(flow, at, effects, &made) {
                Outcome::RollsBack => continue,
                Outcome::Throws => {
                    add(&mut found.throws, at);
                    continue;
                }
                _ => {}
            }
            let known = |source: u32| read(&made, source);
            let next = match &insn.operand {
                _ if insn.opcode == ATHROW => {
                    add(&mut found.throws, at);
                    continue;
                }
                _ if (IRETURN..=RETURN).contains(&insn.opcode) => {
                    let value = match flow.operands(at).first() {
                        Some([source]) => known(*source),
                        _ => Value::Unknown,
                    };
                    add(&mut found.returns, value);
                    continue;
                }
                Operand::Jump(target) if insn.opcode != GOTO && insn.opcode != JSR => {
                    match values::jumps(flow, at, &known) {
                        Some(true) => vec![*target as usize],
                        Some(false) => vec![at + 1],
                        None => self.undecided(flow, at, effects),
                    }
                }
                Operand::Switch(switch) => match values::chosen(flow, at, switch, &known) {
                    Some(case) => vec![case],
                    None => self.undecided(flow, at, effects),
                },
                _ => values::onward(flow, at),
            };
            let value = match flow.calls_one_of(at, &["isRollbackOnly"]) {
                true => Value::Int(1),
                false => values::made(self.program, flow, at, &locals, &known, exc),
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
}
