use super::methods::reach::Methods;
use super::takes::Library;
use super::{Files, finding};
use crate::engine::FileRule;
use crate::engine::finding::Finding;
use crate::engine::source::SourceFile;
use std::collections::BTreeSet;

const ID: &str = "no-lock-taken-twice";

#[derive(Default)]
pub struct LockTakenTwice(pub Files);

impl FileRule for LockTakenTwice {
    fn id(&self) -> &'static str {
        ID
    }

    fn check(&self, file: &SourceFile, _out: &mut Vec<Finding>) {
        self.0.note(file);
    }

    fn finish(&self, _project: &crate::engine::Project, out: &mut Vec<Finding>) {
        let files = self.0.noted();
        let packages = Methods::by_package(&files);
        for (file, facts) in &files {
            let Some(methods) = packages.get(facts.package.as_path()) else {
                continue;
            };
            let mut seen = BTreeSet::new();
            for held in &facts.held {
                let Some(library) = methods.library(&held.holder, &held.take) else {
                    continue;
                };
                if !held.take.holds(library) {
                    continue;
                }
                for again in &held.takes {
                    if again.clashes(&held.take, library) && seen.insert((again.line, again.column)) {
                        let message = message(&held.take.path, held.take.line, None, library);
                        out.push(finding(ID, file, (again.line, again.column), message));
                    }
                }
                for call in &held.calls {
                    let Some(through) = methods.locks_again(call, &held.take, library) else {
                        continue;
                    };
                    if seen.insert((call.line, call.column)) {
                        let message = message(&held.take.path, held.take.line, Some((&call.name, through)), library);
                        out.push(finding(ID, file, (call.line, call.column), message));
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
        Some((called, last)) => format!("`{called}` reaches `{last}`, which locks `{lock}` again"),
    };
    format!(
        "{does} while the guard taken on line {line} is still held: the {waits} waits for itself and never goes on. \
         Drop that guard first, or pass the locked value down."
    )
}
