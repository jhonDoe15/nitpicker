//! `followPaths` of regexp-ast-analysis from a start element onwards (`startMode: "next"`) or into it (`"enter"`):
//! every path after or through the element, with a state carried along, joined where paths meet.
use crate::typescript::rules::regexp::ast::{Id, Kind, Look, Pattern};

/// The operations of a walk; `backward` is the matching direction the element is entered in.
pub trait Ops<S: Clone> {
    fn join(&mut self, states: Vec<S>) -> S;
    fn enter(&mut self, _id: Id, state: S, _backward: bool) -> S {
        state
    }
    fn leave(&mut self, _id: Id, state: S) -> S {
        state
    }
    fn continue_into(&mut self, _id: Id, _state: &S) -> bool {
        true
    }
    fn continue_after(&mut self, _id: Id, _state: &S) -> bool {
        true
    }
    fn continue_outside(&mut self, _assertion: Id, _backward: bool) -> bool {
        false
    }
    /// What a lookaround makes of the state before it, given the joined state of its alternatives.
    fn assert(&mut self, state: S, _joined: S) -> S {
        state
    }
}

enum Next {
    Stop,
    End,
    Element(Id),
    Repeat(Id, Box<Next>),
}

struct Walk<'p, 'o, S: Clone, O: Ops<S>> {
    pattern: &'p Pattern,
    ops: &'o mut O,
    backward: bool,
    state: std::marker::PhantomData<S>,
}

/// The direction an assertion's alternatives match in, or the side it asserts: `getMatchingDirectionFromAssertionKind`.
pub fn assertion_backward(look: Look) -> bool {
    matches!(look, Look::Start | Look::Lookbehind | Look::Word)
}

impl<S: Clone, O: Ops<S>> Walk<'_, '_, S, O> {
    fn enter(&mut self, id: Id, state: S, backward: bool) -> S {
        let state = self.ops.enter(id, state, backward);
        let into = self.ops.continue_into(id, &state);
        let node = self.pattern.node(id).clone();
        let state = if !into {
            state
        } else {
            match node.kind {
                Kind::Assertion(look @ (Look::Lookahead | Look::Lookbehind)) => {
                    let inner = look == Look::Lookbehind;
                    let states = node
                        .children
                        .iter()
                        .map(|alternative| self.alternative(*alternative, state.clone(), inner))
                        .collect();
                    let joined = self.ops.join(states);
                    self.ops.assert(state, joined)
                }
                Kind::Group | Kind::CapturingGroup => {
                    let states = node
                        .children
                        .iter()
                        .map(|alternative| self.alternative(*alternative, state.clone(), backward))
                        .collect();
                    self.ops.join(states)
                }
                Kind::Quantifier if node.max == 0.0 => state,
                Kind::Quantifier if node.min == 0.0 => {
                    let entered = self.enter(node.children[0], state.clone(), backward);
                    self.ops.join(vec![state, entered])
                }
                Kind::Quantifier => self.enter(node.children[0], state, backward),
                _ => state,
            }
        };
        self.ops.leave(id, state)
    }

    fn alternative(&mut self, id: Id, mut state: S, backward: bool) -> S {
        let elements = self.pattern.children(id).to_vec();
        let ordered: Vec<Id> = if backward {
            elements.into_iter().rev().collect()
        } else {
            elements
        };
        for element in ordered {
            state = self.enter(element, state, backward);
            if !self.ops.continue_after(element, &state) {
                break;
            }
        }
        state
    }

    fn next_of(&mut self, id: Id, state: &S) -> Next {
        let pattern = self.pattern;
        let Some(parent) = pattern.parent(id) else {
            return Next::End;
        };
        if !self.ops.continue_after(id, state) {
            return Next::Stop;
        }
        let held = pattern.node(parent);
        if held.kind == Kind::Quantifier {
            let after = self.next_of(parent, state);
            return if held.max <= 1.0 {
                after
            } else {
                Next::Repeat(parent, Box::new(after))
            };
        }
        let elements = pattern.children(parent);
        let index = elements.iter().position(|element| *element == id).unwrap_or(0);
        let next = if self.backward {
            index.checked_sub(1)
        } else {
            Some(index + 1)
        };
        if let Some(&next) = next.and_then(|at| elements.get(at)) {
            return Next::Element(next);
        }
        let Some(holder) = pattern.parent(parent) else {
            return Next::End;
        };
        match pattern.node(holder).kind {
            Kind::Pattern => Next::End,
            Kind::Assertion(_) if !self.ops.continue_outside(holder, self.backward) => Next::End,
            _ => self.next_of(holder, state),
        }
    }

    fn after(&mut self, mut id: Id, mut state: S) -> S {
        loop {
            let mut next = self.next_of(id, &state);
            while let Next::Repeat(quantifier, other) = next {
                let entered = self.enter(quantifier, state.clone(), self.backward);
                state = self.ops.join(vec![state, entered]);
                next = *other;
            }
            match next {
                Next::Stop | Next::End => return state,
                Next::Element(element) => {
                    state = self.enter(element, state, self.backward);
                    id = element;
                }
                Next::Repeat(..) => unreachable!("repeats are unwound above"),
            }
        }
    }
}

/// `followPaths(start, "next", initial, ops, direction)`.
pub fn follow_after<S: Clone, O: Ops<S>>(pattern: &Pattern, start: Id, initial: S, ops: &mut O, backward: bool) -> S {
    let mut walk = Walk {
        pattern,
        ops,
        backward,
        state: std::marker::PhantomData,
    };
    let mut start = start;
    if pattern.node(start).kind == Kind::Alternative {
        let Some(parent) = pattern.parent(start) else {
            return initial;
        };
        match pattern.node(parent).kind {
            Kind::Pattern => return initial,
            Kind::Assertion(_) if !walk.ops.continue_outside(parent, backward) => return initial,
            _ => start = parent,
        }
    }
    walk.after(start, initial)
}

/// `followPaths(start, "enter", initial, ops, direction)`.
pub fn follow_entering<S: Clone, O: Ops<S>>(
    pattern: &Pattern,
    start: Id,
    initial: S,
    ops: &mut O,
    backward: bool,
) -> S {
    let node = pattern.node(start);
    if node.kind == Kind::Alternative {
        let (Some(&first), Some(&last)) = (node.children.first(), node.children.last()) else {
            return follow_after(pattern, start, initial, ops, backward);
        };
        return follow_entering(pattern, if backward { last } else { first }, initial, ops, backward);
    }
    let mut walk = Walk {
        pattern,
        ops,
        backward,
        state: std::marker::PhantomData,
    };
    let state = walk.enter(start, initial, backward);
    walk.after(start, state)
}
