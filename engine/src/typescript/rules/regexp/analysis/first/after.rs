//! `getFirstConsumedCharAfter` and `getFirstCharAfter`: what the pattern consumes, or looks at, right after an
//! element in a matching direction.
use super::consumed::Words;
use super::follow::{Ops, assertion_backward, follow_after};
use super::{FirstConsumed, FirstLook};
use crate::typescript::rules::regexp::analysis::cache::Analysis;
use crate::typescript::rules::regexp::ast::{Id, Kind};

struct After<'a, 'p, 'w> {
    analysis: &'a Analysis<'p>,
    words: &'w mut Words,
}

impl Ops<FirstConsumed> for After<'_, '_, '_> {
    fn join(&mut self, states: Vec<FirstConsumed>) -> FirstConsumed {
        FirstConsumed::union(&states, self.analysis.env.max)
    }

    fn enter(&mut self, id: Id, state: FirstConsumed, backward: bool) -> FirstConsumed {
        let first = (*self.analysis.first_consumed_in(id, backward, self.words)).clone();
        let mut items = [state, first].into_iter();
        FirstConsumed::concat(|| items.next(), self.analysis.env.max)
    }

    fn continue_into(&mut self, _id: Id, _state: &FirstConsumed) -> bool {
        false
    }

    fn continue_after(&mut self, _id: Id, state: &FirstConsumed) -> bool {
        state.empty()
    }

    fn continue_outside(&mut self, assertion: Id, backward: bool) -> bool {
        let Kind::Assertion(look) = self.analysis.pattern.node(assertion).kind else {
            return false;
        };
        assertion_backward(look) != backward
    }
}

impl Analysis<'_> {
    /// `getFirstConsumedCharAfter`.
    pub fn first_consumed_after(&self, id: Id, backward: bool) -> FirstConsumed {
        self.first_consumed_after_in(id, backward, &mut Words::default())
    }

    /// `getFirstCharAfter`.
    pub fn first_char_after(&self, id: Id, backward: bool) -> FirstLook {
        self.first_char_after_in(id, backward, &mut Words::default())
    }

    /// `getFirstCharAfter` with a cache of its own, as a caller that hands in plain flags gets it: nothing is read
    /// from, or left in, the pattern's shared cache.
    pub fn first_char_after_alone(&self, id: Id, backward: bool) -> FirstLook {
        let kept = self.first.take();
        let look = self.first_char_after(id, backward);
        *self.first.borrow_mut() = kept;
        look
    }

    /// `getFirstConsumedChar` with a cache of its own, as `first_char_after_alone`.
    pub fn first_consumed_alone(&self, id: Id, backward: bool) -> FirstConsumed {
        let kept = self.first.take();
        let first = (*self.first_consumed(id, backward)).clone();
        *self.first.borrow_mut() = kept;
        first
    }

    fn first_consumed_after_in(&self, id: Id, backward: bool, words: &mut Words) -> FirstConsumed {
        let mut ops = After { analysis: self, words };
        follow_after(
            self.pattern,
            id,
            FirstConsumed::empty_concat(self.env.max),
            &mut ops,
            backward,
        )
    }

    pub(super) fn first_char_after_in(&self, id: Id, backward: bool, words: &mut Words) -> FirstLook {
        self.first_consumed_after_in(id, backward, words).to_look()
    }
}
