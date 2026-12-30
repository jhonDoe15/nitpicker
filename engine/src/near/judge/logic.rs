//! What a proof that two functions decide the same needs: guards with the same results, and the same code after them.
//! Whether the conditions agree is left to the caller, so this may keep a pair that has no proof.
use crate::near::canonical::effects::is_pure;
use crate::near::keys::{EXACT, KeyMode, key_of, parameter_positions, shape_mode};
use crate::near::text::compare_text;
use crate::near::tree::{Node, Text, Tree, contains, is_jump, make};
use std::collections::HashMap;
use std::sync::Arc;

const MIN_OUTCOMES: usize = 2;
const MAX_OUTCOMES: usize = 12;

struct Decision {
    /// The result of each guard, in the order of its text.
    outcomes: Vec<String>,
    otherwise: String,
}

pub struct Logic {
    /// Absent when a parameter has no type slot.
    signature: Option<String>,
    declares: bool,
    /// The key of the last statement.
    last: Option<String>,
    /// Absent when a guard has no result that can be compared, or when there is neither a guard nor a declared value.
    decision: Option<Decision>,
}

struct Guard<'t> {
    condition: &'t Tree,
    body: Tree,
}

fn only_statement(block: &Tree) -> Option<&Tree> {
    let statements = &block.children;
    statements
        .first()
        .filter(|_| block.is("block") && statements.len() == 1)
}

fn assigns_a_name(statement: &Node) -> bool {
    let expression = statement.children.first().filter(|_| statement.is("evaluate"));
    expression.is_some_and(|assign| assign.is("assign") && assign.value_is("=") && assign.child(0).is_bound())
}

fn is_alone(statement: &Node) -> bool {
    statement.is("if") && statement.child(2).is("none")
}

/// A statement that only gives names their values.
fn is_step(statement: &Tree) -> bool {
    (statement.is("declare") && statement.child(1).is_bound())
        || assigns_a_name(statement)
        || (is_alone(statement) && only_statement(statement.child(1)).is_some_and(|only| assigns_a_name(only)))
}

fn guard_of(statement: &Tree) -> Option<Guard<'_>> {
    let leaves = is_alone(statement) && is_jump(statement.child(1).children.last());
    leaves.then(|| Guard {
        condition: statement.child(0),
        body: statement.child(1).clone(),
    })
}

/// The conditions of the value a function returns last, as guards, and the value that is left.
fn returned_choices<'t>(statement: &'t Tree, guards: &mut Vec<Guard<'t>>) -> Tree {
    let mut returned = statement.children.first().filter(|_| statement.is("return"));
    let mut otherwise = statement.clone();
    while let Some(value) = returned.filter(|value| value.is("conditional")) {
        let result = Arc::new(make("return", vec![value.child(1).clone()]));
        guards.push(Guard {
            condition: value.child(0),
            body: result,
        });
        otherwise = Arc::new(make("return", vec![value.child(2).clone()]));
        returned = Some(value.child(2));
    }
    otherwise
}

fn outcome(guard: &Guard, mode: &KeyMode, parameters: &HashMap<Text, usize>) -> Option<String> {
    let is_local =
        |node: &Tree| node.is_bound() && !node.value.as_ref().is_some_and(|name| parameters.contains_key(name));
    let is_comparable = is_pure(guard.condition) && !contains(&guard.body, &is_local, &|_| false);
    is_comparable.then(|| key_of(only_statement(&guard.body).unwrap_or(&guard.body), mode))
}

/// What the function decides after its first statements, which only give names their values.
fn decision(function: &Tree, statements: &[Tree], declares: bool) -> Option<Decision> {
    let mut guards: Vec<Guard> = statements.iter().map_while(guard_of).collect();
    let rest = &statements[guards.len()..];
    let otherwise = match rest {
        [only] => returned_choices(only, &mut guards),
        _ => Arc::new(make("block", rest.to_vec())),
    };
    if guards.is_empty() && !declares {
        return None;
    }
    let parameters = parameter_positions(function);
    let mode = shape_mode(&parameters);
    let outcomes: Option<Vec<String>> = guards.iter().map(|guard| outcome(guard, &mode, &parameters)).collect();
    let mut outcomes = outcomes?;
    outcomes.sort_by(|left, right| compare_text(left, right));
    Some(Decision {
        outcomes,
        otherwise: format!("{}|{}", key_of(&otherwise, &mode), key_of(&otherwise, &EXACT)),
    })
}

fn signature(function: &Tree) -> Option<String> {
    let parameters = function
        .child(1)
        .children
        .iter()
        .map(|parameter| parameter.children.first());
    let types = std::iter::once(Some(function.child(0))).chain(parameters);
    let keys: Option<Vec<String>> = types
        .map(|of_type| of_type.map(|of_type| key_of(of_type, &EXACT)))
        .collect();
    keys.map(|keys| keys.join("|"))
}

/// What the judge can tell of a tree's logic.
pub enum Reading {
    /// The function has nothing that a proof could compare.
    Nothing,
    /// The tree is no function.
    Unknown,
    Known(Logic),
}

impl Reading {
    pub fn of(tree: &Tree) -> Self {
        if !tree.is("function") {
            return Self::Unknown;
        }
        let statements = &tree.child(2).children;
        let steps = statements.iter().take_while(|statement| is_step(statement)).count();
        let (steps, rest) = statements.split_at(steps);
        let declares = steps.iter().any(|step| step.is("declare"));
        let decision = decision(tree, rest, declares);
        if !declares && decision.is_none() {
            return Self::Nothing;
        }
        Self::Known(Logic {
            signature: signature(tree),
            declares,
            last: statements.last().map(|last| key_of(last, &EXACT)),
            decision,
        })
    }

    /// The key that every function has in common with this one when it decides between the same results.
    pub fn key(&self) -> Option<(&[String], &str)> {
        match self {
            Self::Known(logic) => logic.key(),
            _ => None,
        }
    }

    /// Whether a proof that both do the same is possible.
    pub fn may_equal(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Known(logic), Self::Known(other)) => logic.may_equal(other),
            (Self::Nothing, _) | (_, Self::Nothing) => false,
            _ => true,
        }
    }
}

impl Logic {
    fn key(&self) -> Option<(&[String], &str)> {
        let decision = self.decision.as_ref()?;
        let decides = decision.outcomes.len() >= MIN_OUTCOMES;
        decides.then_some((&*decision.outcomes, &*decision.otherwise))
    }

    /// A proof compares the results of guards, or else declared values. Those it reads up to the first one it cannot,
    /// and the code from there on has to be the same.
    fn may_equal(&self, other: &Self) -> bool {
        let declare = self.declares && other.declares;
        self.signature.is_some()
            && self.signature == other.signature
            && (self.decides_as(other, declare) || (declare && self.last == other.last))
    }

    fn decides_as(&self, other: &Self, declare: bool) -> bool {
        let (Some(own), Some(theirs)) = (&self.decision, &other.decision) else {
            return false;
        };
        let results = |decision: &Decision| {
            let mut results = decision.outcomes.clone();
            results.dedup();
            results
        };
        (declare || !own.outcomes.is_empty())
            && own.outcomes.len().max(theirs.outcomes.len()) <= MAX_OUTCOMES
            && own.otherwise == theirs.otherwise
            && results(own) == results(theirs)
    }
}
