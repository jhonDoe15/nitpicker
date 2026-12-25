//! `limits/project-calls.mts`: the remote call or the message that a function of the project makes, followed into
//! other files as deep as the effects analysis goes.
use crate::typescript::rules::effects::summaries::State;
use crate::typescript::rules::effects::tags::get;
use crate::typescript::rules::fan_out::bounds::ACQUIRES;
use crate::typescript::rules::fan_out::io::{Elsewhere, Invocation};
use crate::typescript::rules::fan_out::resolve::{Env, skipped};
use crate::typescript::rules::fan_out::specs::Kind;
use crate::typescript::rules::held_scopes::owners::compiler_call;
use crate::typescript::rules::typed::types::Types;
use crate::typescript::rules::writes::no_retry_without_idempotency::compiler_node;
use std::cell::RefCell;

const KINDS: [(&str, Kind); 2] = [("remote", Kind::Remote), ("message", Kind::Message)];
const MAX_CALLS: usize = 4;

pub struct ProjectFunctions<'c, 's, 'a, 'v> {
    types: &'c RefCell<Types>,
    state: State,
    env: Env<'s, 'a, 'v>,
}

impl<'c, 's, 'a, 'v> ProjectFunctions<'c, 's, 'a, 'v> {
    /// The run's analysis for this file; `None` when an earlier question of the file was refused.
    pub fn of(types: &'c RefCell<Types>, env: Env<'s, 'a, 'v>, tests: Option<&str>) -> Option<Self> {
        let mut borrowed = types.borrow_mut();
        if borrowed.refused.is_some() {
            return None;
        }
        let mut state: State = borrowed.take_store();
        state.with_tests(tests);
        Some(ProjectFunctions { types, state, env })
    }

    /// `projectCall`.
    pub fn reached(&mut self, call: &Invocation<'v>, depth: usize) -> Elsewhere {
        let mut types = self.types.borrow_mut();
        let written = call.call();
        let node = match written {
            Some(call) => compiler_call(&mut types, call),
            None => compiler_node(&mut types, skipped(call.callee()?)),
        }?;
        let effects = match written {
            Some(_) => self.state.call_effects(&mut types, &node).as_ref().clone(),
            None => self
                .state
                .reference_effects(&mut types, &node, self.env.text(skipped(call.callee()?))),
        };
        let (tag, kind) = KINDS.into_iter().find(|(tag, _)| get(&effects, tag).is_some())?;
        let path = get(&effects, tag)?;
        let via = path.get(1..).and_then(|behind| behind.last()).cloned()?;
        if depth + path.len() > MAX_CALLS || self.state.reaches_method(&mut types, &node, &ACQUIRES) {
            return None;
        }
        Some((kind, via)).filter(|_| types.refused.is_none())
    }

    /// Gives the analysis back for the next file, and whether the compiler refused a question of this one.
    pub fn finish(self) -> bool {
        let mut types = self.types.borrow_mut();
        let refused = types.refused.is_some();
        types.put_store(if refused {
            self.state.after_refusal()
        } else {
            self.state
        });
        refused
    }
}
