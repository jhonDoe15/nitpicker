mod calls;
pub(crate) mod facts;
mod harms;
mod reading;
#[cfg(test)]
mod real_shapes;
#[cfg(test)]
mod tests;
mod walk;

use super::in_transaction::is_a_test_file;
use crate::engine::FileRule;
use crate::engine::finding::Finding;
use crate::engine::source::SourceFile;
use crate::rust::rules::per_item::shape::deferred::skipped_file;
use crate::rust::rules::support::View;
use facts::{Facts, join};
use std::collections::BTreeMap;
use std::sync::Mutex;

const ID: &str = "failed-read-as-empty";

#[derive(Default)]
pub struct FailedReadAsEmpty(Mutex<BTreeMap<String, Facts>>);

impl FileRule for FailedReadAsEmpty {
    fn id(&self) -> &'static str {
        ID
    }

    fn check(&self, file: &SourceFile, _out: &mut Vec<Finding>) {
        if skipped_file(file) || is_a_test_file(file) {
            return;
        }
        let facts = reading::facts(&View::of(file));
        if let Ok(mut known) = self.0.lock() {
            known.insert(file.path.clone(), facts);
        }
    }

    fn finish(&self, _project: &crate::engine::Project, out: &mut Vec<Finding>) {
        let known = self
            .0
            .lock()
            .map(|mut known| std::mem::take(&mut *known))
            .unwrap_or_default();
        let facts: Vec<Facts> = known.into_values().collect();
        join::findings(ID, &facts, out);
    }
}
