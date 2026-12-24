mod chosen;
mod facts;
mod held;
mod reach;
mod takes;
#[cfg(test)]
mod tests;

use crate::engine::FileRule;
use crate::engine::finding::Finding;
use crate::engine::source::SourceFile;
use crate::rust::rules::per_item::shape::deferred::skipped_file;
use crate::rust::rules::support::View;
use facts::Facts;
use reach::Methods;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;
use takes::Library;

const ID: &str = "no-lock-taken-twice";

const NAMES: &[&str] = &["Mutex", "RwLock", ".lock()", ".write()"];

#[derive(Default)]
pub struct LockTakenTwice(Mutex<BTreeMap<String, Facts>>);

impl FileRule for LockTakenTwice {
    fn id(&self) -> &'static str {
        ID
    }

    fn check(&self, file: &SourceFile, _out: &mut Vec<Finding>) {
        if skipped_file(file) || !NAMES.iter().any(|name| file.text.contains(name)) {
            return;
        }
        let facts = facts::of(&View::of(file));
        if let Ok(mut files) = self.0.lock() {
            files.insert(file.path.clone(), facts);
        }
    }

    fn finish(&self, _project: &crate::engine::Project, out: &mut Vec<Finding>) {
        let files = self.0.lock().map(|mut files| std::mem::take(&mut *files)).unwrap_or_default();
        let packages = Methods::by_package(&files);
        for (file, facts) in &files {
            let Some(methods) = packages.get(facts.package.as_path()) else { continue };
            let mut seen = BTreeSet::new();
            for held in &facts.held {
                let Some(library) = methods.library(&held.holder, &held.take) else { continue };
                if !held.take.holds(library) {
                    continue;
                }
                for again in &held.takes {
                    if again.clashes(&held.take, library) && seen.insert((again.line, again.column)) {
                        let message = message(&held.take.path, held.take.line, None, library);
                        out.push(finding(file, again.line, again.column, message));
                    }
                }
                for call in &held.calls {
                    let Some(through) = methods.locks_again(call, &held.take, library) else { continue };
                    if seen.insert((call.line, call.column)) {
                        let message = message(&held.take.path, held.take.line, Some((&call.name, through)), library);
                        out.push(finding(file, call.line, call.column, message));
                    }
                }
            }
        }
    }
}

fn message(path: &[String], line: usize, through: Option<(&str, &str)>, library: Library) -> String {
    let lock = format!("self.{}", path.join("."));
    let waits = if library == Library::Tokio { "task" } else { "thread" };
    let does = match through {
        None => format!("This locks `{lock}` again"),
        Some((called, last)) if called == last => format!("`{called}` locks `{lock}` again"),
        Some((called, last)) => format!("`{called}` calls `{last}`, which locks `{lock}` again"),
    };
    format!(
        "{does} while the guard taken on line {line} is still held: the {waits} waits for itself and never goes on. \
         Drop that guard first, or pass the locked value down."
    )
}

fn finding(file: &str, line: usize, column: usize, message: String) -> Finding {
    Finding {
        file: file.to_string(),
        line,
        column,
        rule: ID.to_string(),
        message,
        symbol: None,
        priority: None,
        arguments: None,
        end: None,
    }
}
