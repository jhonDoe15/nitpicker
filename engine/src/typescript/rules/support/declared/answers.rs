//! Answers about names of other files, kept for the run: many linted files ask for the same ones.
use crate::typescript::resolve::{note_unread, take_unread};
use std::collections::HashMap;
use std::hash::Hash;
use std::path::Path;
use std::sync::Mutex;

/// Each answer is kept with the file that could not be read for it, which every linted file that asks has to note.
pub struct Answers<Question, Answer>(Mutex<HashMap<Question, (Answer, Option<String>)>>);

impl<Question, Answer> Default for Answers<Question, Answer> {
    fn default() -> Self {
        Answers(Mutex::default())
    }
}

impl<Question: Eq + Hash, Answer: Clone> Answers<Question, Answer> {
    pub fn answer(&self, question: Question, read: impl FnOnce() -> Answer) -> Answer {
        let known = self.0.lock().expect("lock").get(&question).cloned();
        let (answer, unread) = known.unwrap_or_else(|| {
            let earlier = take_unread();
            let answer = (read(), take_unread());
            if let Some(file) = earlier {
                note_unread(Path::new(&file));
            }
            self.0.lock().expect("lock").insert(question, answer.clone());
            answer
        });
        if let Some(file) = unread {
            note_unread(Path::new(&file));
        }
        answer
    }
}
