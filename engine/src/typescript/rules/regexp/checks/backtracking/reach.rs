//! `canReachChild` and `isStared` of scslre.
use super::super::super::analysis::cache::Analysis;
use super::super::super::analysis::chars::CharSet;
use super::super::super::analysis::first::follow::{Ops, follow_entering};
use super::super::super::ast::{Id, Kind, Pattern};
use super::repeated::repeated;

#[derive(Clone, Copy, PartialEq)]
enum State {
    Continue,
    Found,
    Stop,
}

struct Reach<'a, 'p> {
    analysis: &'a Analysis<'p>,
    parent: Id,
    child: Id,
    char: &'a CharSet,
}

impl Ops<State> for Reach<'_, '_> {
    fn join(&mut self, states: Vec<State>) -> State {
        if states.iter().all(|state| *state == State::Stop) {
            State::Stop
        } else if states.contains(&State::Found) {
            State::Found
        } else {
            State::Continue
        }
    }

    fn assert(&mut self, state: State, joined: State) -> State {
        if joined == State::Found { joined } else { state }
    }

    fn continue_after(&mut self, id: Id, state: &State) -> bool {
        id != self.parent && *state == State::Continue
    }

    fn continue_into(&mut self, _id: Id, state: &State) -> bool {
        *state == State::Continue
    }

    fn enter(&mut self, id: Id, state: State, _backward: bool) -> State {
        if id == self.child { State::Found } else { state }
    }

    fn leave(&mut self, id: Id, state: State) -> State {
        if state != State::Continue {
            return state;
        }
        let kind = self.analysis.pattern.node(id).kind;
        if matches!(kind, Kind::CapturingGroup | Kind::Group | Kind::Quantifier) {
            return state;
        }
        let element = repeated(self.analysis, id);
        if self.char.is_subset_of(&element.consume.union(&element.assert)) {
            State::Continue
        } else {
            State::Stop
        }
    }
}

/// `canReachChild(parent, child, repeatedChar, direction)`: whether the repeated character leads from entering the
/// parent to the child.
pub fn can_reach_child(analysis: &Analysis, parent: Id, child: Id, char: &CharSet, backward: bool) -> bool {
    let mut ops = Reach {
        analysis,
        parent,
        child,
        char,
    };
    follow_entering(analysis.pattern, parent, State::Continue, &mut ops, backward) == State::Found
}

/// `getEffectiveMaximumRepetition`: how often the element can repeat through the quantifiers around it, up to the
/// nearest assertion.
fn effective_maximum(pattern: &Pattern, id: Id) -> f64 {
    let mut max = 1.0;
    for ancestor in pattern.ancestors(id) {
        let node = pattern.node(ancestor);
        match node.kind {
            Kind::Quantifier => {
                max *= node.max;
                if max == 0.0 {
                    return 0.0;
                }
            }
            Kind::Assertion(_) => break,
            _ => {}
        }
    }
    max
}

/// `isStared`: the element, a quantifier itself or under quantifiers, can repeat more than 20 times.
pub fn is_stared(pattern: &Pattern, id: Id) -> bool {
    let node = pattern.node(id);
    let mut max = effective_maximum(pattern, id);
    if node.kind == Kind::Quantifier {
        max *= node.max;
    }
    max > 20.0
}
