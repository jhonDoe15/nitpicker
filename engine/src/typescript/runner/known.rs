//! Values worked out once per key and shared by the threads of a runner. Two threads that ask for one key at the
//! same time get one value: the second waits. So working a value out starts no parallel work of its own.
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

pub struct Known<Value>(Mutex<HashMap<String, Arc<OnceLock<Value>>>>);

impl<Value> Default for Known<Value> {
    fn default() -> Known<Value> {
        Known(Mutex::default())
    }
}

impl<Value: Clone> Known<Value> {
    pub fn of(&self, key: &str, work_out: impl FnOnce() -> Value) -> Value {
        let entry = {
            let mut known = self.0.lock().unwrap_or_else(PoisonError::into_inner);
            match known.get(key) {
                Some(entry) => entry.clone(),
                None => known.entry(key.to_string()).or_default().clone(),
            }
        };
        entry.get_or_init(work_out).clone()
    }
}
