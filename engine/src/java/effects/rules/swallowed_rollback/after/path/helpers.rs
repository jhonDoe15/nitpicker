//! Whether a method that is called after a failure throws because of what the failure left behind.
use super::super::calls::Outcome;
use super::super::effects::{Changed, Effects, Key};
use super::super::values::{self, Value};
use super::{Paths, Start, read};
use crate::java::bytecode::class::ACC_STATIC;
use crate::java::bytecode::code::Operand;
use crate::java::bytecode::code::opcodes::{GETFIELD, IFNONNULL, IFNULL};
use crate::java::bytecode::descriptor;
use crate::java::effects::flow::method::{MethodFlow, Sources};
use crate::java::effects::flow::origins::Origins;
use std::rc::Rc;

/// How far helpers are followed into others.
const DEPTH: usize = 3;
/// Methods that ask for a value that is missing, which says nothing about the failure.
const ASKS: &[&str] = &["get", "orElseThrow", "requireNonNull"];

impl Paths<'_> {
    fn helpers(&self, flow: &MethodFlow, at: usize) -> Vec<(Rc<MethodFlow>, bool)> {
        if flow.call(at).is_none_or(|call| &*call.name == "<init>") {
            return Vec::new();
        }
        let runs = self.calls.runs(flow, at).unwrap_or_default();
        runs.into_iter().filter(|(body, _)| body.analyzed()).collect()
    }

    /// The operands of the call with the slots of the parameters they go to. Those of a `function` object come after
    /// the values it was made with.
    fn passed<'f>(
        flow: &'f MethodFlow,
        at: usize,
        (body, function): &(Rc<MethodFlow>, bool),
    ) -> Vec<(u32, Sources<'f>)> {
        let receiver = usize::from(body.def().access & ACC_STATIC == 0);
        let count = descriptor::argument_count(&body.def().desc);
        let slots = (0..receiver)
            .map(|_| 0)
            .chain((0..count).map(|position| body.parameter_slot(position)));
        let operands = &flow.operands(at)[usize::from(*function)..];
        let made_with = if *function {
            (receiver + count).saturating_sub(operands.len())
        } else {
            0
        };
        slots.skip(made_with).zip(operands.iter().copied()).collect()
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
        let helpers = self.helpers(flow, at);
        if helpers.is_empty() {
            return false;
        }
        let before = if inside {
            effects.changed_without(program, flow, at)
        } else {
            effects.changed.clone()
        };
        let mut state = before.of_the_object();
        state.keys.extend(effects.state_of(program, flow, at));
        let known = Changed {
            keys: before.keys.clone(),
            ..Changed::default()
        };
        helpers.iter().any(|helper| {
            let passed = Self::passed(flow, at, helper);
            let mut changed = state.clone();
            for (position, (slot, value)) in passed.iter().enumerate().filter(|_| inside) {
                let object = position == 0 && !helper.1 && flow.receiver(at).is_some();
                let shown = if object { &known } else { &before }.shows(program, flow, value);
                if shown || effects.makes(flow, value) {
                    changed.keys.insert(Key::Parameter(*slot));
                }
            }
            self.depends_on(&helper.0, &changed, 0)
                || ((inside || nested) && self.decided(flow, &helper.0, &passed, made))
        })
    }

    fn library_checks(&self, flow: &MethodFlow, at: usize) -> bool {
        self.calls.outcome(flow, at) == Outcome::Checks
            && !flow.calls_one_of(at, ASKS)
            && flow
                .call(at)
                .is_some_and(|call| !self.program.index.is_project(&call.owner))
            && self.helpers(flow, at).is_empty()
            || self.calls.unknown_function(flow, at)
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
                self.helpers(body, node)
                    .iter()
                    .filter(|next| next.0.id != body.id)
                    .any(|next| {
                        let mut inner = changed.of_the_object();
                        for (slot, value) in Self::passed(body, node, next) {
                            let this = slot == 0 && Origins::new(body).identity(Some(value)).parameters.contains(0);
                            let other = !this || changed.keys.contains(&Key::Parameter(0));
                            if other && changed.shows(self.program, body, value) {
                                inner.keys.insert(Key::Parameter(slot));
                            }
                        }
                        self.depends_on(&next.0, &inner, depth + 1)
                    })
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
            let Some(first) = all.next().filter(|first| all.all(|other| other == *first)) else {
                continue;
            };
            if let Some(local) = locals.get_mut(*slot as usize) {
                *local = first;
                known |= matches!(first, Value::Null | Value::Empty | Value::Int(_) | Value::Positive);
            }
        }
        if !known || body.id == flow.id {
            return false;
        }
        self.depth.set(self.depth.get() + 1);
        let start = Start {
            at: 0,
            locals,
            made: Vec::new(),
        };
        let ends = self.ends(body, start, &Effects::of_object(body, Changed::default()), None);
        self.depth.set(self.depth.get() - 1);
        ends.returns.is_empty() && !ends.throws.is_empty()
    }
}
