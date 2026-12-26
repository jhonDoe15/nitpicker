//! `getFirstConsumedChar`: the characters an element starts with in a matching direction, kept per element and
//! direction across the whole pattern as the plugin's cache keeps them.
use super::follow::assertion_backward;
use super::{FirstConsumed, FirstLook};
use crate::typescript::rules::regexp::analysis::cache::Analysis;
use crate::typescript::rules::regexp::analysis::{is_empty_backreference, is_strict_backreference};
use crate::typescript::rules::regexp::ast::{Id, Kind, Look};
use std::rc::Rc;

/// The word boundaries being worked out, `ImplOptions` of one top-level question.
#[derive(Default)]
pub struct Words(Vec<Id>);

impl Analysis<'_> {
    fn max(&self) -> u32 {
        self.env.max
    }

    /// `getFirstConsumedChar` of one element.
    pub fn first_consumed(&self, id: Id, backward: bool) -> Rc<FirstConsumed> {
        self.first_consumed_in(id, backward, &mut Words::default())
    }

    /// `getFirstConsumedChar` of a list of alternatives.
    pub fn first_consumed_of(&self, alternatives: &[Id], backward: bool) -> FirstConsumed {
        self.alternatives_in(alternatives, backward, &mut Words::default())
    }

    pub(super) fn alternatives_in(&self, alternatives: &[Id], backward: bool, words: &mut Words) -> FirstConsumed {
        let items: Vec<FirstConsumed> = alternatives
            .iter()
            .map(|at| (*self.first_consumed_in(*at, backward, words)).clone())
            .collect();
        FirstConsumed::union(&items, self.max())
    }

    pub(super) fn first_consumed_in(&self, id: Id, backward: bool, words: &mut Words) -> Rc<FirstConsumed> {
        if let Some(known) = self.first.borrow().get(&(id, backward)) {
            return known.clone();
        }
        let result = Rc::new(self.uncached(id, backward, words));
        self.first.borrow_mut().insert((id, backward), result.clone());
        result
    }

    fn uncached(&self, id: Id, backward: bool, words: &mut Words) -> FirstConsumed {
        let node = self.pattern.node(id);
        let max = self.max();
        match node.kind {
            Kind::Assertion(look) => self.assertion(id, look, backward, words),
            Kind::Character | Kind::CharacterSet(_) | Kind::CharacterClass | Kind::ExpressionCharacterClass => {
                let set = self.set(id);
                if set.words.is_empty() {
                    return FirstConsumed {
                        char: set.chars.clone(),
                        exact: true,
                        look: None,
                    };
                }
                let ends = set.word_sets().into_iter().filter_map(|word| {
                    if backward {
                        word.last().cloned()
                    } else {
                        word.first().cloned()
                    }
                });
                let char = ends.fold(set.chars.clone(), |union, end| union.union(&end));
                let consumed = FirstConsumed {
                    char,
                    exact: true,
                    look: None,
                };
                if set.has_empty_word() {
                    consumed.optional()
                } else {
                    consumed
                }
            }
            Kind::Quantifier => {
                if node.max == 0.0 {
                    return FirstConsumed::empty_concat(max);
                }
                let first = self.first_consumed_in(node.children[0], backward, words);
                if node.min == 0.0 {
                    first.optional()
                } else {
                    (*first).clone()
                }
            }
            Kind::Alternative => {
                let mut elements: Vec<Id> = node.children.clone();
                if backward {
                    elements.reverse();
                }
                let mut next = elements.into_iter();
                FirstConsumed::concat(
                    || {
                        next.next()
                            .map(|element| (*self.first_consumed_in(element, backward, words)).clone())
                    },
                    max,
                )
            }
            Kind::CapturingGroup | Kind::Group => self.alternatives_in(&node.children.clone(), backward, words),
            Kind::Backreference => {
                if is_empty_backreference(self.pattern, id, self.flags) {
                    return FirstConsumed::empty_concat(max);
                }
                let mut resolved = (*self.first_consumed_in(node.resolved[0], backward, words)).clone();
                if resolved.exact && resolved.char.size() > 1 {
                    resolved.exact = false;
                }
                if is_strict_backreference(self.pattern, id) {
                    resolved
                } else {
                    resolved.optional()
                }
            }
            _ => FirstConsumed::empty_concat(max),
        }
    }

    fn assertion(&self, id: Id, look: Look, backward: bool, words: &mut Words) -> FirstConsumed {
        let env = self.env;
        let misdirected = || {
            FirstLook {
                char: env.all.clone(),
                edge: true,
                exact: false,
            }
            .to_consumed()
        };
        let word_assertion = |negate: bool| {
            let char = if negate { env.word.negate() } else { env.word.clone() };
            FirstLook {
                char,
                edge: negate,
                exact: true,
            }
            .to_consumed()
        };
        let negate = self.pattern.node(id).negate;
        match look {
            Look::Word => {
                if words.0.contains(&id) {
                    return misdirected();
                }
                words.0.push(id);
                let before = self.first_char_after_in(id, !backward, words);
                words.0.pop();
                if before.char.is_disjoint_with(&env.word) {
                    word_assertion(negate)
                } else if !before.edge && before.char.is_subset_of(&env.word) {
                    word_assertion(!negate)
                } else {
                    misdirected()
                }
            }
            Look::Start | Look::End if assertion_backward(look) != backward => misdirected(),
            Look::Start | Look::End if self.flags.multiline => FirstLook {
                char: env.line_terminator.clone(),
                edge: true,
                exact: true,
            }
            .to_consumed(),
            Look::Start | Look::End => FirstLook {
                char: env.empty.clone(),
                edge: true,
                exact: true,
            }
            .to_consumed(),
            _ if assertion_backward(look) != backward => misdirected(),
            _ => self.lookaround(id, backward, words),
        }
    }

    fn lookaround(&self, id: Id, backward: bool, words: &mut Words) -> FirstConsumed {
        let node = self.pattern.node(id);
        let alternatives = node.children.clone();
        if !node.negate {
            return self
                .alternatives_in(&alternatives, backward, words)
                .to_look()
                .to_consumed();
        }
        let misdirected = || {
            FirstLook {
                char: self.env.all.clone(),
                edge: true,
                exact: false,
            }
            .to_consumed()
        };
        if self
            .pattern
            .descendants(id)
            .skip(1)
            .any(|at| matches!(self.pattern.node(at).kind, Kind::Assertion(_)))
        {
            return misdirected();
        }
        let first = self.alternatives_in(&alternatives, backward, words);
        let (_, max) = self.length_range_of(&alternatives);
        if first.empty() {
            return FirstConsumed {
                char: self.env.empty.clone(),
                exact: true,
                look: None,
            };
        }
        if !first.exact || max != 1.0 {
            return misdirected();
        }
        FirstLook {
            char: first.char.negate(),
            edge: true,
            exact: true,
        }
        .to_consumed()
    }
}
