//! Ported from `elsewhere/value-paths.mts`: where a created value goes, step by step, inside its function.
use super::calls::{
    called_by, ends_when_done, function_around, is_call, is_child, is_inline, is_kept_or_dropped, is_returned, runs_at_once, starts,
    takes_in,
};
use super::local_names::{LocalNames, bound_names};
use crate::typescript::rules::effects::flow::{is_class_like, is_function_like};
use crate::typescript::rules::effects::views::At;
use crate::typescript::types::tables::kind as k;
use std::collections::{HashSet, VecDeque};

const PASSING_OPERATORS: [u32; 4] = [k::AMPERSAND_AMPERSAND_TOKEN, k::BAR_BAR_TOKEN, k::COMMA_TOKEN, k::QUESTION_QUESTION_TOKEN];
const PASSING: [u32; 12] = [
    k::PARENTHESIZED_EXPRESSION,
    k::AS_EXPRESSION,
    k::TYPE_ASSERTION_EXPRESSION,
    k::SATISFIES_EXPRESSION,
    k::NON_NULL_EXPRESSION,
    k::AWAIT_EXPRESSION,
    k::ARRAY_LITERAL_EXPRESSION,
    k::OBJECT_LITERAL_EXPRESSION,
    k::PROPERTY_ASSIGNMENT,
    k::SHORTHAND_PROPERTY_ASSIGNMENT,
    k::SPREAD_ASSIGNMENT,
    k::SPREAD_ELEMENT,
];
const ENDING: [u32; 15] = [
    k::CASE_CLAUSE,
    k::DO_STATEMENT,
    k::EXPRESSION_STATEMENT,
    k::FOR_IN_STATEMENT,
    k::FOR_OF_STATEMENT,
    k::IF_STATEMENT,
    k::POSTFIX_UNARY_EXPRESSION,
    k::PREFIX_UNARY_EXPRESSION,
    k::SWITCH_STATEMENT,
    k::TEMPLATE_SPAN,
    k::THROW_STATEMENT,
    k::TYPE_OF_EXPRESSION,
    k::TYPE_QUERY,
    k::VOID_EXPRESSION,
    k::WHILE_STATEMENT,
];

/// Where a value goes next: other nodes of the function, or makers that hold it. No step at all: it leaves.
#[derive(Default)]
struct Next {
    values: Vec<At>,
    holders: Vec<At>,
}
type Step = Option<Next>;

const LEAVES: Step = None;

fn ends() -> Step {
    Some(Next::default())
}

fn goes_to(values: Vec<At>) -> Step {
    Some(Next { values, holders: Vec::new() })
}

fn held_by(holder: Option<At>) -> Step {
    holder.map(|holder| Next { values: Vec::new(), holders: vec![holder] })
}

fn receiver_of(call: &At) -> Option<At> {
    call.child("expression").filter(|callee| callee.is(k::PROPERTY_ACCESS_EXPRESSION))?.child("expression")
}

/// The walk over the nodes a created value reaches, all in the file that creates it.
struct Paths<'n> {
    seen: HashSet<u32>,
    names: &'n mut LocalNames,
}

impl Paths<'_> {
    fn named_step(&mut self, name: Option<At>, near: &At) -> Step {
        let mut values = Vec::new();
        for bound in bound_names(&name?) {
            values.extend(self.names.uses_of(&bound, near)?.iter().cloned());
        }
        goes_to(values)
    }

    fn local_step(&mut self, object: &At) -> Step {
        if self.names.is_made_here(object) { self.named_step(Some(object.clone()), object) } else { LEAVES }
    }

    fn assigned_step(&mut self, value: &At, target: &At) -> Step {
        if target.is(k::IDENTIFIER) {
            return self.named_step(Some(target.clone()), target);
        }
        let object = target.child("expression").filter(|_| target.is(k::PROPERTY_ACCESS_EXPRESSION))?;
        if object.is(k::THIS_KEYWORD) {
            return held_by(target.chain().find(|ancestor| is_class_like(ancestor.kind())));
        }
        if self.names.is_closure(value) { LEAVES } else { self.local_step(&object) }
    }

    fn binary_step(&mut self, value: &At, parent: At) -> Step {
        let operator = parent.child("operatorToken")?.kind();
        if PASSING_OPERATORS.contains(&operator) {
            return goes_to(vec![parent]);
        }
        let assigned = is_child(&parent, "right", value) && (k::FIRST_ASSIGNMENT..=k::LAST_ASSIGNMENT).contains(&operator);
        if assigned { self.assigned_step(value, &parent.child("left")?) } else { ends() }
    }

    fn given_step(&mut self, value: &At, call: At) -> Step {
        let receiver = receiver_of(&call);
        let listener = self.names.is_closure(value);
        if listener && receiver.as_ref().is_some_and(|receiver| self.seen.contains(&receiver.index)) {
            return ends();
        }
        if listener && runs_at_once(value, &call) {
            return if is_inline(value) { ends() } else { goes_to(vec![call]) };
        }
        if takes_in(&call) || (listener && is_kept_or_dropped(&call)) {
            return LEAVES;
        }
        let taken = receiver.and_then(|receiver| self.local_step(&receiver));
        if call.parent().is_some_and(|parent| parent.is(k::EXPRESSION_STATEMENT)) {
            return taken;
        }
        let values = taken.map(|next| next.values).unwrap_or_default();
        goes_to(std::iter::once(call).chain(values).collect())
    }

    fn call_step(&mut self, value: &At, call: At) -> Step {
        if !is_child(&call, "expression", value) {
            return self.given_step(value, call);
        }
        if starts(&call) { LEAVES } else { ends() }
    }

    fn operand_step(&mut self, value: &At, parent: At) -> Step {
        match parent.kind() {
            k::BINARY_EXPRESSION => self.binary_step(value, parent),
            k::PROPERTY_ACCESS_EXPRESSION | k::ELEMENT_ACCESS_EXPRESSION if !is_child(&parent, "expression", value) => ends(),
            k::PROPERTY_ACCESS_EXPRESSION | k::ELEMENT_ACCESS_EXPRESSION => goes_to(vec![parent]),
            k::CONDITIONAL_EXPRESSION if is_child(&parent, "condition", value) => ends(),
            k::CONDITIONAL_EXPRESSION => goes_to(vec![parent]),
            kind if PASSING.contains(&kind) => goes_to(vec![parent]),
            _ => LEAVES,
        }
    }

    fn kept_step(&mut self, value: &At, parent: At) -> Step {
        match parent.kind() {
            k::VARIABLE_DECLARATION | k::PARAMETER => self.named_step(parent.child("name"), value),
            k::PROPERTY_DECLARATION if parent.table.has_modifier(parent.index, k::STATIC_KEYWORD) => LEAVES,
            k::PROPERTY_DECLARATION => held_by(parent.parent()),
            _ if is_call(&parent) => self.call_step(value, parent),
            _ => self.operand_step(value, parent),
        }
    }

    fn function_step(&mut self, value: &At) -> Step {
        if value.is(k::FUNCTION_DECLARATION) && value.child("name").is_some() {
            return self.named_step(value.child("name"), value);
        }
        let literal = value.parent().filter(|parent| parent.is(k::OBJECT_LITERAL_EXPRESSION))?;
        goes_to(vec![literal])
    }

    /// `resultsOf`: the calls that get what a function of this function returns.
    fn results_of(&mut self, function: &At) -> Step {
        let parent = function.parent()?;
        if is_inline(function) && is_call(&parent) {
            return goes_to(vec![parent]);
        }
        let named = if parent.is(k::VARIABLE_DECLARATION) { parent } else { function.clone() };
        let local = named.is(k::VARIABLE_DECLARATION) || named.is(k::FUNCTION_DECLARATION);
        let name = named.child("name").filter(|_| local)?.identifier()?;
        goes_to(self.names.uses_of(&name, &named)?.iter().filter_map(called_by).collect())
    }

    fn returned_step(&mut self, value: &At) -> Step {
        let function = function_around(value)?;
        let callback = function.parent().is_some_and(|parent| is_call(&parent) && runs_at_once(&function, &parent));
        if callback || self.seen.contains(&function.index) { self.results_of(&function) } else { held_by(Some(function)) }
    }

    fn step_from(&mut self, value: &At) -> Step {
        if is_function_like(value.kind()) && !is_inline(value) {
            return self.function_step(value);
        }
        if is_returned(value) {
            return self.returned_step(value);
        }
        let parent = value.parent()?;
        if ENDING.contains(&parent.kind()) { ends() } else { self.kept_step(value, parent) }
    }
}

/// `holdersOf`: the classes and functions that hold a created value; `None` when it leaves its function.
pub fn holders_of(creation: &At, names: &mut LocalNames) -> Option<Vec<At>> {
    let mut paths = Paths { seen: HashSet::from([creation.index]), names };
    let mut values = VecDeque::from([creation.clone()]);
    let mut holders = Vec::new();
    while let Some(value) = values.pop_front() {
        if !value.same(creation) && ends_when_done(&value) {
            continue;
        }
        let found = paths.step_from(&value)?;
        holders.extend(found.holders);
        values.extend(found.values.into_iter().filter(|each| paths.seen.insert(each.index)));
    }
    Some(holders)
}
