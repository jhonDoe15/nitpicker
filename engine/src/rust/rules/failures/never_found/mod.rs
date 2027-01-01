mod judged;
mod sites;
#[cfg(test)]
mod tests;

use super::in_transaction::is_a_test_file;
use crate::behaviours::{Answer, for_crate_of};
use crate::engine::FileRule;
use crate::engine::finding::Finding;
use crate::engine::source::SourceFile;
use crate::rust::rules::per_item::shape::deferred::skipped_file;
use crate::rust::rules::support::View;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Mutex;

const ID: &str = "not-found-never-returned";
const BEHAVIOUR: &str = "sqlx/execute-never-row-not-found";
const MESSAGE: &str = "`execute` never fails with `sqlx::Error::RowNotFound`, so this \"not found\" answer is \
                       never given: an update or delete that matches no row succeeds with `rows_affected() == 0`. \
                       Check `rows_affected()`, or use `fetch_one`, with `RETURNING` for a write where the database \
                       has it.";

#[derive(Clone, PartialEq, Eq, Hash)]
struct Name {
    owner: Option<String>,
    name: String,
    count: usize,
}

struct Handed {
    to: Name,
    position: usize,
    at: Finding,
}

#[derive(Default)]
struct Facts {
    functions: HashMap<Name, Vec<Vec<usize>>>,
    handed: Vec<Handed>,
}

#[derive(Default)]
pub struct NotFoundNeverReturned(Mutex<Facts>);

impl FileRule for NotFoundNeverReturned {
    fn id(&self) -> &'static str {
        ID
    }

    fn check(&self, file: &SourceFile, out: &mut Vec<Finding>) {
        if skipped_file(file) || is_a_test_file(file) {
            return;
        }
        let view = View::of(file);
        let functions = judged::functions(&view);
        let waits = file.text.contains("execute") && for_crate_of(BEHAVIOUR, Path::new(&file.path)) == Answer::Holds;
        let sites = if waits {
            sites::found(&view)
        } else {
            sites::Sites::default()
        };
        out.extend(sites.dead);
        let Ok(mut facts) = self.0.lock() else { return };
        for (name, judged) in functions {
            facts.functions.entry(name).or_default().push(judged);
        }
        facts.handed.extend(sites.handed);
    }

    fn finish(&self, _project: &crate::engine::Project, out: &mut Vec<Finding>) {
        let facts = self.0.lock().map_or_default(|mut facts| std::mem::take(&mut *facts));
        let mut reported = HashSet::new();
        for one in facts.handed {
            let all_judge = facts
                .functions
                .get(&one.to)
                .is_some_and(|found| found.iter().all(|judged| judged.contains(&one.position)));
            if all_judge && reported.insert((one.at.file.clone(), one.at.line, one.at.column)) {
                out.push(one.at);
            }
        }
    }
}
