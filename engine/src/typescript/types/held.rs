//! A loaded program that further sessions join. Each asks a checker of its own, so none waits for another, and the
//! program is read, resolved and kept in memory once however many there are.
use super::direct::own::Own;
use super::linked::Linked;
use std::sync::{Arc, Mutex, PoisonError};

/// The snapshot of a program that several sessions ask, released when the last of them is dropped.
pub struct Held {
    pub(super) linked: Linked,
    pub(super) snapshot: u64,
    /// Checkers of ended sessions whose memory the program still points into.
    parked: Mutex<Vec<Box<Own>>>,
}

impl Held {
    pub(super) fn new(linked: Linked, snapshot: u64) -> Arc<Held> {
        Arc::new(Held {
            linked,
            snapshot,
            parked: Mutex::default(),
        })
    }

    pub(super) fn park(&self, own: Box<Own>) {
        self.parked.lock().unwrap_or_else(PoisonError::into_inner).push(own);
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        let parked = self.parked.get_mut().unwrap_or_else(PoisonError::into_inner);
        parked.clear();
        let question = serde_json::json!({ "snapshot": self.snapshot }).to_string();
        let released = self.linked.answer("release", question.as_bytes());
        drop(released);
    }
}
