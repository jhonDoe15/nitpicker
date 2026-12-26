//! Answers an exact resolver worked out while a guard refused part of the work. What #2152 ruled out is an answer cut
//! short by a guard that was up when the question was asked reaching a later question asked without that guard. Such
//! an answer is kept with the outer guards that refused and how far each was up, and given again only when they all
//! stand exactly that way. A guard raised and dropped while the answer was worked out refuses the same way whatever
//! was asked first, so an answer only such guards cut short is cached like one no guard touched. A question asked over
//! and over from inside a call being resolved is so worked out once instead of once per way of reaching it.
use super::Resolver;
use crate::java::types::model::Type;

/// A guard that refused work: an expression being looked at, a call being picked, a call being mapped.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Guard {
    Busy(usize),
    Picked(usize),
    Mapped(usize),
}

/// An answer kept with the outer guards that refused while it was worked out, each with how far it was up.
pub type Kept = (Vec<(Guard, u8)>, Option<Type>);

impl Resolver<'_> {
    /// Notes a refusal: the answer in progress is no longer the one a fresh question gets.
    pub(super) fn refuse(&self, guard: Guard) {
        self.skipped.set(self.skipped.get() + 1);
        if self.exact {
            self.refused.borrow_mut().push(guard);
        }
    }

    /// Marks an expression as being looked at; when it already is, an exact resolver notes the refusal.
    pub(super) fn claim(&self, node: tree_sitter::Node) -> bool {
        let claimed = self.busy.borrow_mut().insert(node.id());
        if !claimed && self.exact {
            self.refuse(Guard::Busy(node.id()));
        }
        claimed
    }

    /// Where the refusals of a question start in the record. With no guard up, every refusal noted so far is of a
    /// guard dropped since, so the record starts over.
    pub(super) fn mark_refusals(&self) -> usize {
        let mut refused = self.refused.borrow_mut();
        if self.busy.borrow().is_empty() && self.resolving.borrow().is_empty() && self.mapping.borrow().is_empty() {
            refused.clear();
        }
        refused.len()
    }

    /// How far a guard is up: a turn counter refuses by the turns taken before, so its count matters, not only a limit.
    fn level(&self, guard: Guard) -> u8 {
        match guard {
            Guard::Busy(id) => u8::from(self.busy.borrow().contains(&id)),
            Guard::Picked(id) => self.resolving.borrow().get(&id).copied().unwrap_or(0),
            Guard::Mapped(id) => self.mapping.borrow().get(&id).copied().unwrap_or(0),
        }
    }

    /// The answer kept for an expression under guards standing as they do now, its refusals noted again. Of several,
    /// the one kept with the most guards: it was worked out the closest to the way things stand.
    pub(super) fn guarded_answer(&self, id: usize) -> Option<Option<Type>> {
        let guarded = self.guarded.borrow();
        let standing = |guards: &[(Guard, u8)]| guards.iter().all(|(guard, level)| self.level(*guard) == *level);
        let fitting = guarded.get(&id)?.iter().filter(|(guards, _)| standing(guards));
        let (guards, kind) = fitting.max_by_key(|(guards, _)| guards.len())?;
        self.skipped.set(self.skipped.get() + 1);
        self.refused.borrow_mut().extend(guards.iter().map(|(guard, _)| *guard));
        Some(kind.clone())
    }

    /// The refusals since `mark` by guards still up, with how far each is up: those that were up before the question.
    /// The ones raised inside it are dropped from the record, which so stays as long as the guards up at a time.
    fn outer_refusals(&self, mark: usize) -> Vec<(Guard, u8)> {
        let mut refused = self.refused.borrow_mut();
        let start = mark.min(refused.len());
        let tail: Vec<Guard> = refused.drain(start..).collect();
        drop(refused);
        let mut outer: Vec<(Guard, u8)> = Vec::new();
        for guard in tail {
            let level = self.level(guard);
            if level > 0 && !outer.iter().any(|(known, _)| *known == guard) {
                outer.push((guard, level));
            }
        }
        self.refused.borrow_mut().extend(outer.iter().map(|(guard, _)| *guard));
        outer
    }

    /// Keeps an answer worked out while guards refused work: for every question when only guards raised inside it
    /// refused, otherwise for the questions asked while the outer guards that refused stand the same way.
    pub(super) fn keep_guarded(&self, id: usize, mark: usize, kind: Option<&Type>) {
        let outer = self.outer_refusals(mark);
        if outer.is_empty() {
            self.cache.borrow_mut().insert(id, kind.cloned());
            return;
        }
        let mut guarded = self.guarded.borrow_mut();
        let kept = guarded.entry(id).or_default();
        if !kept.iter().any(|(guards, _)| *guards == outer) {
            kept.push((outer, kind.cloned()));
        }
    }
}
