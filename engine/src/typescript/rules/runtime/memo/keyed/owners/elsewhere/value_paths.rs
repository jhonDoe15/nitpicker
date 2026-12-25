//! Ported from `elsewhere/value-paths.mts`: where a created value goes, step by step, inside its function.
use super::calls::{
    called_by, ends_when_done, entered_by, function_around, hands_on_result, is_call, is_child, is_dropped_creation,
    is_inline, is_kept_or_dropped, is_returned, keeps, receiver_of, runs_at_once, starts, takes_in,
};
use super::local_names::{LocalNames, argument_for, bound_names, is_new, name_inside};
use super::plain_data::{gives_back, is_plain_data};
use crate::typescript::rules::effects::flow::{is_class_like, is_function_like};
use crate::typescript::rules::effects::views::At;
use crate::typescript::rules::typed::types::Types;
use crate::typescript::types::tables::kind as k;
use std::collections::{HashMap, HashSet, VecDeque};
use std::rc::Rc;

const PASSING_OPERATORS: [u32; 4] = [
    k::AMPERSAND_AMPERSAND_TOKEN,
    k::BAR_BAR_TOKEN,
    k::COMMA_TOKEN,
    k::QUESTION_QUESTION_TOKEN,
];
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
    Some(Next {
        values,
        holders: Vec::new(),
    })
}

fn held_by(holder: Option<At>) -> Step {
    holder.map(|holder| Next {
        values: Vec::new(),
        holders: vec![holder],
    })
}

type Files = HashMap<Rc<str>, LocalNames>;
type Place = (Rc<str>, u32);

fn place_of(node: &At) -> Place {
    (Rc::clone(&node.path), node.index)
}

/// The walk over the nodes a created value reaches, in the file that creates it and in the functions it goes into.
struct Paths<'n> {
    seen: HashSet<Place>,
    entered: HashSet<Place>,
    types: &'n mut Types,
    files: &'n mut Files,
}

impl Paths<'_> {
    fn names(&mut self, near: &At) -> &mut LocalNames {
        self.files.entry(Rc::clone(&near.path)).or_default()
    }

    fn named_step(&mut self, name: Option<At>, near: &At) -> Step {
        let mut values = Vec::new();
        for bound in bound_names(&name?) {
            values.extend(self.names(near).uses_of(&bound, near)?.iter().cloned());
        }
        goes_to(values)
    }

    fn local_step(&mut self, object: &At) -> Step {
        if self.names(object).is_made_here(object) {
            self.named_step(Some(object.clone()), object)
        } else {
            LEAVES
        }
    }

    fn assigned_step(&mut self, value: &At, target: &At) -> Step {
        if target.is(k::IDENTIFIER) {
            return self.named_step(Some(target.clone()), target);
        }
        let object = target
            .child("expression")
            .filter(|_| target.is(k::PROPERTY_ACCESS_EXPRESSION))?;
        if object.is(k::THIS_KEYWORD) {
            return held_by(target.chain().find(|ancestor| is_class_like(ancestor.kind())));
        }
        if self.names(value).is_closure(value) {
            LEAVES
        } else {
            self.local_step(&object)
        }
    }

    fn binary_step(&mut self, value: &At, parent: At) -> Step {
        let operator = parent.child("operatorToken")?.kind();
        if PASSING_OPERATORS.contains(&operator) {
            return goes_to(vec![parent]);
        }
        let assigned =
            is_child(&parent, "right", value) && (k::FIRST_ASSIGNMENT..=k::LAST_ASSIGNMENT).contains(&operator);
        if assigned {
            self.assigned_step(value, &parent.child("left")?)
        } else {
            ends()
        }
    }

    fn taken_step(&mut self, call: At) -> Step {
        let receiver = receiver_of(&call);
        let taken = receiver.as_ref().and_then(|receiver| self.local_step(receiver));
        let taken_away = taken.is_none() && keeps(&call) && !receiver.is_some_and(is_new);
        if taken_away || call.parent().is_some_and(|parent| parent.is(k::EXPRESSION_STATEMENT)) {
            return taken;
        }
        let values = taken.map(|next| next.values).unwrap_or_default();
        goes_to(std::iter::once(call).chain(values).collect())
    }

    /// `insideStep`: into the function of the project that is called with the value.
    fn inside_step(&mut self, value: &At, call: At) -> Step {
        let parameter = entered_by(self.types, &argument_for(value), &call)?;
        let inside = self.named_step(name_inside(value, &parameter), &parameter)?;
        self.entered.insert(place_of(&parameter.parent()?));
        goes_to(std::iter::once(call).chain(inside.values).collect())
    }

    fn closure_step(&mut self, value: &At, call: At) -> Step {
        if receiver_of(&call).is_some_and(|receiver| self.seen.contains(&place_of(&receiver))) {
            return ends();
        }
        if runs_at_once(value, &call) {
            return if is_inline(value) { ends() } else { goes_to(vec![call]) };
        }
        if takes_in(&call) {
            return LEAVES;
        }
        if is_kept_or_dropped(&call) {
            self.inside_step(value, call)
        } else {
            self.taken_step(call)
        }
    }

    fn given_step(&mut self, value: &At, call: At) -> Step {
        if self.names(value).is_closure(value) || runs_at_once(value, &call) {
            return self.closure_step(value, call);
        }
        if takes_in(&call) {
            return LEAVES;
        }
        self.taken_step(call.clone()).or_else(|| self.inside_step(value, call))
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
            k::PROPERTY_ACCESS_EXPRESSION | k::ELEMENT_ACCESS_EXPRESSION if !is_child(&parent, "expression", value) => {
                ends()
            }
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
        let literal = value
            .parent()
            .filter(|parent| parent.is(k::OBJECT_LITERAL_EXPRESSION))?;
        goes_to(vec![literal])
    }

    /// `resultsOf`: the calls that get what a function of this function returns.
    fn results_of(&mut self, function: &At) -> Step {
        let parent = function.parent()?;
        if is_inline(function) && is_call(&parent) {
            return goes_to(vec![parent]);
        }
        let named = if parent.is(k::VARIABLE_DECLARATION) {
            parent
        } else {
            function.clone()
        };
        let local = named.is(k::VARIABLE_DECLARATION) || named.is(k::FUNCTION_DECLARATION);
        let name = named.child("name").filter(|_| local)?.identifier()?;
        goes_to(
            self.names(&named)
                .uses_of(&name, &named)?
                .iter()
                .filter_map(called_by)
                .collect(),
        )
    }

    fn returned_step(&mut self, value: &At) -> Step {
        let function = function_around(value)?;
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
            return LEAVES;
        }
        if value.parent().is_some_and(|parent| ENDING.contains(&parent.kind())) {
            return ends();
        }
        self.kept_step(value, argument_for(value).parent()?)
    }
}

/// `holdersOf`: the classes and functions that hold a created value; `None` when it leaves its function.
pub fn holders_of(types: &mut Types, creation: &At, files: &mut Files) -> Option<Vec<At>> {
    let mut paths = Paths {
        seen: HashSet::from([place_of(creation)]),
        entered: HashSet::new(),
        types,
        files,
    };
    let mut values = VecDeque::from([creation.clone()]);
    let mut holders = Vec::new();
    while let Some(value) = values.pop_front() {
        if paths.is_over(&value, creation) {
            continue;
        }
        let found = paths.step_from(&value)?;
        holders.extend(found.holders);
        values.extend(
            found
                .values
                .into_iter()
                .filter(|each| paths.seen.insert(place_of(each))),
        );
    }
    Some(holders)
}
