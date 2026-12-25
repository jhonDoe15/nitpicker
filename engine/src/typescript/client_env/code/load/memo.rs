//! What names of other modules give, remembered for the run: many modules ask the same of a few settings files.
use super::values::{Evaluated, Val};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;

/// A name of a module, the arguments when it is called, and how far the answer may follow others.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Question {
    pub file: PathBuf,
    pub name: String,
    pub given: Option<Vec<Val>>,
    pub depth: usize,
    pub process: bool,
}

#[derive(Default)]
pub struct Memo(Mutex<HashMap<Question, Option<Evaluated>>>);

impl Memo {
    /// The remembered answer, or what `run` finds. Two threads may both work one out, and get the same.
    pub fn answer(&self, question: Question, run: impl FnOnce(&Question) -> Option<Evaluated>) -> Option<Evaluated> {
        if let Some(known) = self.0.lock().expect("lock").get(&question) {
            return known.clone();
        }
        let found = run(&question);
        self.0.lock().expect("lock").insert(question, found.clone());
        found
    }
}
