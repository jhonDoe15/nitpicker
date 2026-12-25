//! Ported from `elsewhere/paths/given-values.mts`: what becomes of a value that a call gets.
use super::super::calls::{
    called_by, entered_by, is_inline, is_kept_or_dropped, keeps, keeps_result, receiver_of, runs_at_once, starts,
    takes_in,
};
use super::super::local_names::{argument_for, is_new, name_inside};
use super::steps::{Next, Paths, Step, Stop, ends, goes_to, place_of};
use crate::typescript::rules::effects::views::At;
use crate::typescript::types::tables::kind as k;

fn is_dropped(call: &At) -> bool {
    call.parent().is_some_and(|parent| parent.is(k::EXPRESSION_STATEMENT))
}

fn with_guesses(taken: Next, inside: Step) -> Step {
    match inside {
        Err(Stop::Kept) => Err(Stop::Kept),
        Err(Stop::Unknown) => Ok(taken),
        Ok(inside) => Ok(Next {
            guesses: inside.values,
            ..taken
        }),
    }
}

impl Paths<'_> {
    /// `insideStep`: into the function of the project that is called with the value.
    fn inside_step(&mut self, value: &At, call: &At) -> Step {
        let parameter = entered_by(self.types, &argument_for(value), call).ok_or(Stop::Unknown)?;
        self.entered
            .extend(parameter.parent().map(|function| place_of(&function)));
        self.named_step(name_inside(value, &parameter), &parameter)
    }

    fn taken_step(&mut self, call: &At) -> Step {
        let receiver = receiver_of(call);
        let taken = receiver
            .as_ref()
            .map_or(Err(Stop::Unknown), |receiver| self.local_step(receiver));
        match taken {
            Ok(taken) if is_dropped(call) => Ok(taken),
            Ok(taken) => goes_to(std::iter::once(call.clone()).chain(taken.values).collect()),
            Err(stop) if keeps(call) && !receiver.is_some_and(is_new) => Err(stop),
            Err(_) if is_dropped(call) => Err(Stop::Unknown),
            Err(_) => goes_to(vec![call.clone()]),
        }
    }

    fn handed_step(&mut self, value: &At, call: &At) -> Step {
        match self.inside_step(value, call) {
            Ok(inside) => goes_to(std::iter::once(call.clone()).chain(inside.values).collect()),
            Err(Stop::Kept) => Err(Stop::Kept),
            Err(Stop::Unknown) => {
                let handler = receiver_of(call).is_some() && self.names(value).is_closure(value);
                Err(if handler && is_dropped(call) {
                    Stop::Kept
                } else {
                    Stop::Unknown
                })
            }
        }
    }

    fn is_run_here(&mut self, value: &At, call: &At) -> bool {
        let known = receiver_of(call).is_some_and(|receiver| self.seen.contains(&place_of(&receiver)));
        known && self.names(value).is_closure(value)
    }

    /// `givenStep`.
    pub fn given_step(&mut self, value: &At, call: At) -> Step {
        if self.is_run_here(value, &call) {
            return ends();
        }
        if runs_at_once(value, &call) {
            return if is_inline(value) { ends() } else { goes_to(vec![call]) };
        }
        if starts(&call) {
            return Err(Stop::Kept);
        }
        if takes_in(&call) {
            let inside = self.inside_step(value, &call).map_err(|_| Stop::Kept)?;
            return with_guesses(
                Next {
                    values: vec![call],
                    ..Next::default()
                },
                Ok(inside),
            );
        }
        let given_away = is_kept_or_dropped(&call) && self.names(value).is_closure(value);
        match if given_away {
            Err(Stop::Unknown)
        } else {
            self.taken_step(&call)
        } {
            Ok(taken) => {
                let inside = self.inside_step(value, &call);
                with_guesses(taken, inside)
            }
            Err(Stop::Kept) => Err(Stop::Kept),
            Err(Stop::Unknown) => self.handed_step(value, &call),
        }
    }

    /// `callbackStep`: the result of a function written in a call, also as the function of the project gets it.
    pub fn callback_step(&mut self, callback: &At, call: At) -> Step {
        if keeps_result(&call) {
            return Err(Stop::Unknown);
        }
        let Some(parameter) = entered_by(self.types, callback, &call) else {
            return goes_to(vec![call]);
        };
        self.entered
            .extend(parameter.parent().map(|function| place_of(&function)));
        let uses = self.uses_of_names(parameter.child("name"), &parameter)?;
        Ok(Next {
            values: vec![call],
            guesses: uses.iter().filter_map(called_by).collect(),
            ..Next::default()
        })
    }
}
