//! State an analysis keeps for the run, beside the compiler's answers: taken out of the handle while a rule
//! works with it, and put back after; the rule drops what may rest on a refused answer.
use crate::typescript::rules::typed::types::Types;
use rustc_hash::FxHashMap;
use std::any::{Any, TypeId};
use std::sync::{Arc, Mutex, PoisonError};

type Fact = Arc<dyn Any + Send + Sync>;

/// A fact some session made or is making; none while there is no answer to keep.
type Place = Arc<Mutex<Option<Fact>>>;

/// What the sessions of one call work out once between them: facts about the text of the project, which hold no type
/// or symbol of one session. By type, and a number of the rule's own.
#[derive(Clone, Default)]
pub struct Common(Arc<Mutex<FxHashMap<(TypeId, usize), Place>>>);

impl Types {
    /// These types, for one of several sessions with the same project.
    pub fn sharing(mut self, common: &Common) -> Types {
        self.common = common.clone();
        self
    }

    /// The fact the first session to ask makes with `make`; only those who ask for the same one wait for it. `make`
    /// may not ask for the fact it makes. A fact that rests on a refused answer is not kept.
    pub fn common<T: Send + Sync + 'static>(&mut self, number: usize, make: impl FnOnce(&mut Types) -> T) -> Arc<T> {
        let mut places = self.common.0.lock().unwrap_or_else(PoisonError::into_inner);
        let place = Arc::clone(places.entry((TypeId::of::<T>(), number)).or_default());
        drop(places);
        let mut fact = place.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(Ok(known)) = fact.clone().map(Arc::downcast::<T>) {
            return known;
        }
        let made = Arc::new(make(self));
        if self.refused.is_none() {
            *fact = Some(Arc::clone(&made) as Fact);
        }
        made
    }

    pub fn take_store<T: Default + 'static>(&mut self) -> T {
        self.stores
            .remove(&TypeId::of::<T>())
            .and_then(|stored| stored.downcast::<T>().ok())
            .map_or_default(|stored| *stored)
    }

    pub fn put_store<T: 'static>(&mut self, value: T) {
        self.stores.insert(TypeId::of::<T>(), Box::new(value) as Box<dyn Any>);
    }
}

#[cfg(test)]
mod tests {
    use super::Common;
    use crate::typescript::rules::typed::types::Types;

    fn session(common: &Common) -> Types {
        Types::blind("/a.ts", "").sharing(common)
    }

    #[test]
    fn sessions_make_a_fact_once_and_one_fact_may_rest_on_another() {
        let common = Common::default();
        let (mut first, mut second) = (session(&common), session(&common));
        assert_eq!(*first.common(0, |_| 1), 1);
        assert_eq!(*second.common(0, |_| 2), 1);
        assert_eq!(*second.common(1, |types| *types.common(0, |_| 3) + 4), 5);
    }

    #[test]
    fn a_fact_of_a_refused_file_is_not_kept() {
        let common = Common::default();
        let (mut first, mut second) = (session(&common), session(&common));
        first.refused = Some("no answer".to_string());
        assert_eq!(*first.common(0, |_| 1), 1);
        assert_eq!(*second.common(0, |_| 2), 2);
    }
}
