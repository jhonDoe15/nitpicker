//! Whether a method that is called after a failure throws because of what the failure left behind.
use super::super::super::tx::targets::{self, Target};
use super::super::calls::Outcome;
use super::super::effects::{Changed, Effects, Key};
use super::super::values::{self, Value};
use super::{Paths, Start, read};
use crate::java::bytecode::class::ACC_STATIC;
use crate::java::bytecode::code::Operand;
use crate::java::bytecode::code::opcodes::*;
use crate::java::bytecode::descriptor;
use crate::java::effects::flow::method::{MethodFlow, Sources};
use crate::java::effects::flow::origins::Origins;
use std::rc::Rc;

/// How far helpers are followed into others.
const DEPTH: usize = 3;
/// Methods that ask for a value that is missing, which says nothing about the failure.
const ASKS: &[&str] = &["get", "orElseThrow", "requireNonNull"];

impl Paths<'_> {
    fn helper(&self, flow: &MethodFlow, at: usize) -> Option<Rc<MethodFlow>> {
        let call = flow.call(at)?;
        if !self.program.index.is_project(&call.owner) || &*call.name == "<init>" {
            return None;
        }
        match targets::target(self.program, targets::direct(flow, at), call) {
            Target::One(body) if body.analyzed() => Some(body),
            _ => None,
        }
    }

    /// The operands of the call with the slots of the parameters they go to.
    fn passed<'f>(&self, flow: &'f MethodFlow, at: usize, body: &MethodFlow) -> Vec<(u32, Sources<'f>)> {
        let receiver = usize::from(body.def().access & ACC_STATIC == 0);
        let count = descriptor::argument_count(&body.def().desc);
        let slots = (0..receiver).map(|_| 0).chain((0..count).map(|position| body.parameter_slot(position)));
        slots.zip(flow.operands(at).iter().copied()).collect()
    }

    /// Whether the call throws because of the failure. In a handler that is so when a test in the helper depends on
    /// what the handler changed or made, or when a constant decides it; after one, only when it depends on a field
    /// of the object that shows the failure.
    pub(super) fn helper_throws(&self, flow: &MethodFlow, at: usize, effects: &Effects, made: &[(u32, Value)]) -> bool {
        let program = self.program;
        let inside = effects.holds(at);
        if inside && self.library_checks(flow, at) {
            let changed = effects.changed_without(program, flow, at);
            return flow.operands(at).iter().any(|one| changed.shows(program, flow, one));
        }
        if flow.call(at).is_none() || self.depth.get() >= DEPTH {
            return false;
        }
        let nested = self.depth.get() > 0;
        if !inside && !nested && effects.changed.of_the_object().is_empty() {
            return false;
        }
        let Some(body) = self.helper(flow, at) else { return false };
        let passed = self.passed(flow, at, &body);
        let before = if inside { effects.changed_without(program, flow, at) } else { effects.changed.clone() };
        let mut changed = before.of_the_object();
        changed.keys.extend(effects.state_of(program, flow, at));
        if inside {
            for (position, (slot, value)) in passed.iter().enumerate() {
                let object = position == 0 && flow.receiver(at).is_some();
                let known = Changed { keys: before.keys.clone(), ..Changed::default() };
                let shown = if object { &known } else { &before }.shows(program, flow, value);
                if shown || effects.makes(flow, value) {
                    changed.keys.insert(Key::Parameter(*slot));
                }
            }
        }
        self.depends_on(&body, &changed, 0) || ((inside || nested) && self.decided(flow, &body, &passed, made))
    }

    fn library_checks(&self, flow: &MethodFlow, at: usize) -> bool {
        self.calls.outcome(flow, at) == Outcome::Checks
            && !flow.calls_one_of(at, ASKS)
            && flow.call(at).is_some_and(|call| !self.program.index.is_project(&call.owner))
    }

    /// Whether a test of the method, or of one it calls, throws on one side and shows one of the changes.
    fn depends_on(&self, body: &MethodFlow, changed: &Changed, depth: usize) -> bool {
        if changed.is_empty() || depth >= DEPTH {
            return false;
        }
        let effects = Effects::of_object(body, changed.clone());
        (0..body.len()).any(|node| match body.insn(node).map(|insn| &insn.operand) {
            Some(Operand::Jump(_) | Operand::Switch(_)) => {
                self.one_side_throws(body, node)
                    && effects.show_at(self.program, body, node)
                    && !self.guards(body, node)
            }
            Some(Operand::Method(_)) => {
                if self.library_checks(body, node) {
                    return effects.show_at(self.program, body, node);
                }
                let Some(next) = self.helper(body, node) else { return false };
                let mut inner = changed.of_the_object();
                for (slot, value) in self.passed(body, node, &next) {
                    let this = slot == 0 && Origins::new(body).identity(Some(value)).parameters.contains(0);
                    if changed.shows(self.program, body, value) && !(this && !changed.keys.contains(&Key::Parameter(0)))
                    {
                        inner.keys.insert(Key::Parameter(slot));
                    }
                }
                next.id != body.id && self.depends_on(&next, &inner, depth + 1)
            }
            _ => false,
        })
    }

    /// Whether the test only keeps a missing value out: it throws on `null`, and what it asks is a parameter or part
    /// of one.
    fn guards(&self, body: &MethodFlow, at: usize) -> bool {
        let Some(target) = body.jump(at).filter(|_| body.is(at, IFNULL) || body.is(at, IFNONNULL)) else {
            return false;
        };
        let missing = if body.is(at, IFNULL) { target } else { at + 1 };
        let instance = body.def().access & ACC_STATIC == 0;
        let identity = Origins::new(body).identity(body.operands(at).first().copied());
        let own = |source: &u32| {
            let receiver = Origins::new(body).identity(body.receiver(*source as usize)).parameters;
            body.is(*source as usize, GETFIELD) && instance && receiver.contains(0)
        };
        self.calls.returning(body).get(missing) != Some(&true) && !identity.terminals.items().iter().any(own)
    }

    /// Whether the constants the call hands over leave the helper no way to return.
    fn decided(
        &self,
        flow: &MethodFlow,
        body: &MethodFlow,
        passed: &[(u32, Sources<'_>)],
        made: &[(u32, Value)],
    ) -> bool {
        let mut locals = values::unknown(body);
        let mut known = false;
        for (slot, value) in passed {
            let mut all = value.iter().map(|source| read(made, *source));
            let Some(first) = all.next().filter(|first| all.all(|other| other == *first)) else { continue };
            if let Some(local) = locals.get_mut(*slot as usize) {
                *local = first;
                known |= matches!(first, Value::Null | Value::Empty | Value::Int(_) | Value::Positive);
            }
        }
        if !known || body.id == flow.id {
            return false;
        }
        self.depth.set(self.depth.get() + 1);
        let start = Start { at: 0, locals, made: Vec::new() };
        let ends = self.ends(body, start, &Effects::of_object(body, Changed::default()), None);
        self.depth.set(self.depth.get() - 1);
        ends.returns.is_empty() && !ends.throws.is_empty()
    }
}
