//! Ported from `elsewhere/paths/value-paths.mts`: where a created value goes, step by step, inside its function.
mod given_values;
mod steps;
use super::calls::{
    called_by, ends_when_done, function_around, hands_on_result, is_call, is_child, is_dropped_creation, is_inline,
    is_returned, runs_at_once, starts,
};
use super::local_names::argument_for;
use super::plain_data::{gives_back, is_plain_data};
use crate::typescript::rules::effects::flow::{is_class_like, is_function_like};
use crate::typescript::rules::effects::views::At;
use crate::typescript::rules::typed::types::Types;
use crate::typescript::types::tables::kind as k;
use std::collections::{HashSet, VecDeque};
pub use steps::Files;
use steps::{ENDING, Next, PASSING, PASSING_OPERATORS, Paths, Step, Stop, ends, goes_to, held_by, place_of};

impl Paths<'_> {
    fn assigned_step(&mut self, value: &At, target: &At) -> Step {
        if target.is(k::IDENTIFIER) {
            return self.named_step(Some(target.clone()), target);
        }
        let object = target
            .child("expression")
            .filter(|_| target.is(k::PROPERTY_ACCESS_EXPRESSION) || target.is(k::ELEMENT_ACCESS_EXPRESSION))
            .ok_or(Stop::Unknown)?;
        if object.is(k::THIS_KEYWORD) {
            return held_by(target.chain().find(|ancestor| is_class_like(ancestor.kind())));
        }
        let step = self.local_step(&object);
        if step.is_ok() && self.names(value).is_closure(value) {
            Err(Stop::Unknown)
        } else {
            step
        }
    }

    fn binary_step(&mut self, value: &At, parent: At) -> Step {
        let operator = parent.child("operatorToken").ok_or(Stop::Unknown)?.kind();
        if PASSING_OPERATORS.contains(&operator) {
            return goes_to(vec![parent]);
        }
        let assigned =
            is_child(&parent, "right", value) && (k::FIRST_ASSIGNMENT..=k::LAST_ASSIGNMENT).contains(&operator);
        if assigned {
            self.assigned_step(value, &parent.child("left").ok_or(Stop::Unknown)?)
        } else {
            ends()
        }
    }

    fn call_step(&mut self, value: &At, call: At) -> Step {
        if !is_child(&call, "expression", value) {
            return self.given_step(value, call);
        }
        if starts(&call) && !self.names(value).is_closure(value) {
            Err(Stop::Kept)
        } else {
            ends()
        }
    }

    fn operand_step(&mut self, value: &At, parent: At) -> Step {
        match parent.kind() {
            k::BINARY_EXPRESSION => self.binary_step(value, parent),
            k::PROPERTY_ACCESS_EXPRESSION | k::ELEMENT_ACCESS_EXPRESSION if !is_child(&parent, "expression", value) => {
                ends()
            }
            k::PROPERTY_ACCESS_EXPRESSION | k::ELEMENT_ACCESS_EXPRESSION => goes_to(vec![parent]),
            k::CONDITIONAL_EXPRESSION if is_child(&parent, "condition", value) => ends(),
            k::CONDITIONAL_EXPRESSION => goes_to(vec![parent]),
            kind if PASSING.contains(&kind) => goes_to(vec![parent]),
            _ => Err(Stop::Unknown),
        }
    }

    fn kept_step(&mut self, value: &At, parent: At) -> Step {
        match parent.kind() {
            k::VARIABLE_DECLARATION | k::PARAMETER => self.named_step(parent.child("name"), value),
            k::PROPERTY_DECLARATION if parent.table.has_modifier(parent.index, k::STATIC_KEYWORD) => Err(Stop::Kept),
            k::PROPERTY_DECLARATION => held_by(parent.parent()),
            _ if is_call(&parent) => self.call_step(value, parent),
            _ => self.operand_step(value, parent),
        }
    }

    fn function_step(&mut self, value: &At) -> Step {
        if value.is(k::FUNCTION_DECLARATION) && value.child("name").is_some() {
            return self.named_step(value.child("name"), value);
        }
        let literal = value
            .parent()
            .filter(|parent| parent.is(k::OBJECT_LITERAL_EXPRESSION))
            .ok_or(Stop::Unknown)?;
        goes_to(vec![literal])
    }

    /// `resultsOf`: the calls that get what a function of this function returns.
    fn results_of(&mut self, function: &At) -> Step {
        let parent = function.parent().ok_or(Stop::Unknown)?;
        if is_inline(function) && is_call(&parent) {
            return self.callback_step(function, parent);
        }
        let named = if parent.is(k::VARIABLE_DECLARATION) {
            parent
        } else {
            function.clone()
        };
        let local = named.is(k::VARIABLE_DECLARATION) || named.is(k::FUNCTION_DECLARATION);
        let Some(name) = named.child("name").filter(|_| local).and_then(|name| name.identifier()) else {
            return held_by(Some(function.clone()));
        };
        goes_to(
            self.names(&named)
                .uses_of(&name, &named)
                .ok_or(Stop::Kept)?
                .iter()
                .filter_map(called_by)
                .collect(),
        )
    }

    fn returned_step(&mut self, value: &At) -> Step {
        let function = function_around(value).ok_or(Stop::Unknown)?;
        let callback = function
            .parent()
            .is_some_and(|parent| is_call(&parent) && runs_at_once(&function, &parent));
        if self.entered.contains(&place_of(&function)) {
            return ends();
        }
        let handed_on = callback || hands_on_result(&function) || self.seen.contains(&place_of(&function));
        if handed_on {
            self.results_of(&function)
        } else {
            held_by(Some(function))
        }
    }

    fn is_over(&mut self, value: &At, creation: &At) -> bool {
        if value.same(creation) || is_function_like(value.kind()) {
            return false;
        }
        if ends_when_done(value) {
            return !gives_back(self.types, value, creation);
        }
        if let Some(known) = self.names(value).plain.get(&value.index) {
            return *known;
        }
        let plain = is_plain_data(self.types, value);
        self.names(value).plain.insert(value.index, plain);
        plain
    }

    fn step_from(&mut self, value: &At) -> Step {
        if is_function_like(value.kind()) && !is_inline(value) {
            return self.function_step(value);
        }
        if is_returned(value) {
            return self.returned_step(value);
        }
        if is_dropped_creation(value) {
            return Err(Stop::Unknown);
        }
        if value.parent().is_some_and(|parent| ENDING.contains(&parent.kind())) {
            return ends();
        }
        self.kept_step(value, argument_for(value).parent().ok_or(Stop::Unknown)?)
    }

    fn guess(&mut self, value: At, pending: &mut VecDeque<At>) {
        if self.seen.insert(place_of(&value)) {
            self.guessed.insert(place_of(&value));
            pending.push_back(value);
        }
    }

    /// `follow`: a node that only a guess had reached is read again when the value surely goes there.
    fn follow(&mut self, next: Next, guess: bool, pending: &mut VecDeque<At>) {
        for value in next.values {
            if guess {
                self.guess(value, pending);
            } else if self.guessed.remove(&place_of(&value)) || self.seen.insert(place_of(&value)) {
                pending.push_back(value);
            }
        }
        for value in next.guesses {
            self.guess(value, pending);
        }
    }
}

/// `holdersOf`: the classes and functions that hold a created value; `None` when it leaves its function.
pub fn holders_of(types: &mut Types, creation: &At, files: &mut Files) -> Option<Vec<At>> {
    let seen = HashSet::from([place_of(creation)]);
    let mut paths = Paths {
        seen,
        guessed: HashSet::new(),
        entered: HashSet::new(),
        types,
        files,
    };
    let mut pending = VecDeque::from([creation.clone()]);
    let mut holders = Vec::new();
    while let Some(value) = pending.pop_front() {
        let guess = paths.guessed.contains(&place_of(&value));
        if paths.is_over(&value, creation) {
            continue;
        }
        match paths.step_from(&value) {
            Ok(mut next) => {
                let held = std::mem::take(&mut next.holders);
                holders.extend(held.into_iter().filter(|_| !guess));
                paths.follow(next, guess, &mut pending);
            }
            Err(Stop::Unknown) if guess => {}
            Err(_) => return None,
        }
    }
    Some(holders)
}
