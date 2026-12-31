//! A function read as the statements that run first, the guards that leave it and what it does otherwise.
use super::terms::{Scope, is_integer_type, logic_term};
use crate::near::canonical::effects::is_pure;
use crate::near::keys::{EXACT, KeyMode, key_of, parameter_positions, shape_mode};
use crate::near::tree::{Tree, contains, make};
use crate::typescript::rules::logic_terms::Term;
use std::collections::HashMap;
use std::sync::Arc;

pub(super) struct Guard {
    condition: Tree,
    body: Tree,
}

pub(super) struct Program {
    pub(super) scope: Scope,
    pub(super) declared: Vec<(String, bool)>,
    guards: Vec<Guard>,
    fallback: Tree,
}

pub(super) fn term(kind: &'static str, value: Option<&str>, children: Vec<Term>) -> Term {
    Term::new(kind, value, children)
}

fn assignment_of(statement: &Tree) -> Option<(&Tree, &Tree)> {
    let expression = statement.children.first().filter(|_| statement.is("evaluate"))?;
    let target = expression.children.first()?;
    let is_plain = expression.is("assign") && expression.value_is("=") && target.is_bound();
    is_plain.then(|| (target, expression.child(1)))
}

struct Step<'t> {
    target: &'t Tree,
    value: &'t Tree,
    condition: Option<&'t Tree>,
}

fn conditional_assignment(statement: &Tree) -> Option<Step<'_>> {
    if !statement.is("if") {
        return None;
    }
    let [condition, then, otherwise] = &statement.children[..] else {
        return None;
    };
    let only = (then.is("block") && then.children.len() == 1).then(|| &then.children[0])?;
    let (target, value) = assignment_of(only)?;
    otherwise.is("none").then_some(Step {
        target,
        value,
        condition: Some(condition),
    })
}

fn integered(value: Option<Term>, integer: bool) -> Option<Term> {
    value.map(|mut value| {
        value.integer |= integer;
        value
    })
}

impl Program {
    fn preamble_step<'t>(&mut self, statement: &'t Tree) -> Option<Option<Step<'t>>> {
        if statement.is("declare") && statement.child(1).is_bound() {
            let name = statement.child(1);
            let value = statement.child(2);
            let text = name.value.as_deref().unwrap_or("undefined").to_string();
            self.declared.push((text, is_integer_type(statement.child(0))));
            return Some((!value.is("none")).then_some(Step {
                target: name,
                value,
                condition: None,
            }));
        }
        if let Some((target, value)) = assignment_of(statement) {
            return Some(Some(Step {
                target,
                value,
                condition: None,
            }));
        }
        conditional_assignment(statement).map(Some)
    }

    fn apply(&mut self, step: &Step) -> bool {
        if !(is_pure(step.value) && step.condition.is_none_or(|condition| is_pure(condition))) {
            return false;
        }
        let name = step.target.value.as_deref().unwrap_or("undefined").to_string();
        let integer = self
            .declared
            .iter()
            .find(|(declared, _)| *declared == name)
            .is_some_and(|(_, integer)| *integer);
        let value = integered(logic_term(step.value, &self.scope), integer);
        let Some(condition) = step.condition else {
            let is_built = value.is_some();
            self.scope.locals.insert(name, value);
            return is_built;
        };
        let current = self.scope.locals.get(&name).cloned().flatten();
        let joined = logic_term(condition, &self.scope)
            .zip(value)
            .zip(current)
            .map(|((condition, value), current)| term("conditional", None, vec![condition, value, current]));
        let joined = integered(joined, integer);
        let is_built = joined.is_some();
        self.scope.locals.insert(name, joined);
        is_built
    }

    fn is_preamble(&mut self, statement: &Tree) -> bool {
        match self.preamble_step(statement) {
            Some(Some(step)) => self.apply(&step),
            Some(None) => true,
            None => false,
        }
    }
}

fn parameters_of(tree: &Tree) -> HashMap<String, Term> {
    let parameters = &tree.child(1).children;
    let named = parameters.iter().enumerate().filter_map(|(index, parameter)| {
        let name = parameter.children.get(1).filter(|name| name.is_bound())?;
        let mut value = term("name", Some(&format!("$p{index}")), Vec::new());
        value.integer = parameter.children.first().is_some_and(|kind| is_integer_type(kind));
        Some((name.value.as_deref().unwrap_or("undefined").to_string(), value))
    });
    named.collect()
}

fn guard_of(statement: &Tree) -> Option<Guard> {
    if !statement.is("if") {
        return None;
    }
    let [condition, then, otherwise] = &statement.children[..] else {
        return None;
    };
    let leaves = then.children.last().is_some_and(|last| last.is_jump());
    (otherwise.is("none") && leaves).then(|| Guard {
        condition: condition.clone(),
        body: then.clone(),
    })
}

fn returning(value: &Tree) -> Tree {
    Arc::new(make("return", vec![value.clone()]))
}

fn returned_choices(statement: &Tree) -> (Vec<Guard>, Tree) {
    let mut guards = Vec::new();
    let mut current = statement.clone();
    loop {
        let value = current.children.first().filter(|_| current.is("return"));
        let Some(value) = value.filter(|value| value.is("conditional")) else {
            break;
        };
        let [condition, when_true, when_false] = &value.children[..] else {
            break;
        };
        guards.push(Guard {
            condition: condition.clone(),
            body: returning(when_true),
        });
        current = returning(when_false);
    }
    (guards, current)
}

pub(super) fn program_of(file: &str, tree: &Tree) -> Program {
    let strict = [".java", ".kt", ".kts", ".py"].iter().any(|end| file.ends_with(end));
    let mut program = Program {
        scope: Scope {
            parameters: parameters_of(tree),
            locals: HashMap::new(),
            strict_equality: strict,
        },
        declared: Vec::new(),
        guards: Vec::new(),
        fallback: returning(tree),
    };
    let statements = &tree.child(2).children;
    let preamble = statements.iter().position(|statement| !program.is_preamble(statement));
    let rest = preamble.map_or(&statements[..0], |at| &statements[at..]);
    let guard_count = rest.iter().position(|statement| guard_of(statement).is_none());
    program.guards = rest[..guard_count.unwrap_or(rest.len())]
        .iter()
        .filter_map(guard_of)
        .collect();
    let remainder = guard_count.map_or(&rest[..0], |at| &rest[at..]);
    program.fallback = match remainder {
        [single] => {
            let (guards, fallback) = returned_choices(single);
            program.guards.extend(guards);
            fallback
        }
        _ => Arc::new(make("block", remainder.to_vec())),
    };
    program
}

fn uses_locals(node: &Tree, parameters: &HashMap<String, Term>) -> bool {
    contains(
        node,
        &|current| current.is_bound() && !parameters.contains_key(current.value.as_deref().unwrap_or("undefined")),
        &|_| false,
    )
}

pub(super) struct Outcome {
    pub(super) condition: Term,
    pub(super) key: String,
}

pub(super) fn outcomes_of(program: &Program, tree: &Tree) -> Option<Vec<Outcome>> {
    let positions = parameter_positions(tree);
    let mode: KeyMode = shape_mode(&positions);
    let outcomes = program.guards.iter().map(|guard| {
        let condition = is_pure(&guard.condition)
            .then(|| logic_term(&guard.condition, &program.scope))
            .flatten()?;
        if uses_locals(&guard.body, &program.scope.parameters) {
            return None;
        }
        let only = (guard.body.is("block") && guard.body.children.len() == 1).then(|| &guard.body.children[0]);
        let key = key_of(only.unwrap_or(&guard.body), &mode);
        Some(Outcome { condition, key })
    });
    outcomes.collect()
}

pub(super) fn fallback_key(program: &Program, tree: &Tree) -> String {
    let positions = parameter_positions(tree);
    let mode = shape_mode(&positions);
    format!(
        "{}|{}",
        key_of(&program.fallback, &mode),
        key_of(&program.fallback, &EXACT)
    )
}
