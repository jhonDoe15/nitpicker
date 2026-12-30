//! State an analysis keeps for the run, beside the compiler's answers: taken out of the handle while a rule
//! works with it, and put back after; the rule drops what may rest on a refused answer.
use crate::typescript::rules::typed::types::Types;
use rustc_hash::FxHashMap;
use std::any::{Any, TypeId};
use std::sync::{Arc, Mutex, PoisonError};

type Fact = Arc<dyn Any + Send + Sync>;

/// What the sessions of one call work out once between them: facts about the text of the project, which hold no type
/// or symbol of one session. By type, and a number of the rule's own.
#[derive(Clone, Default)]
pub struct Common(Arc<Mutex<FxHashMap<(TypeId, usize), Fact>>>);

impl Types {
    /// These types, for one of several sessions with the same project.
    pub fn sharing(mut self, common: &Common) -> Types {
        self.common = common.clone();
        self
    }

    /// The fact the first session to ask makes with `make`; the others wait for it. `make` may not ask for another
    /// one. A fact that rests on a refused answer is not kept.
    pub fn common<T: Send + Sync + 'static>(&mut self, number: usize, make: impl FnOnce(&mut Types) -> T) -> Arc<T> {
        let common = self.common.clone();
        let mut facts = common.0.lock().unwrap_or_else(PoisonError::into_inner);
        let key = (TypeId::of::<T>(), number);
        if let Some(Ok(known)) = facts.get(&key).cloned().map(Arc::downcast::<T>) {
            return known;
        }
        let made = Arc::new(make(self));
        if self.refused.is_none() {
            facts.insert(key, Arc::clone(&made) as Fact);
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
