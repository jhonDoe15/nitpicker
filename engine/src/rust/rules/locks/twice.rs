use super::methods::Held;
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

/// The places that take a held lock again, each with its message.
fn taken_again(methods: &Methods, held: &Held) -> Vec<((usize, usize), String)> {
    let library = methods.library(&held.holder, &held.take);
    let Some(library) = library.filter(|library| held.take.holds(*library)) else {
        return Vec::new();
    };
    let told = |through| message(&held.take.path, held.take.line, through, library);
    let direct = held.takes.iter().filter(|again| again.clashes(&held.take, library));
    let direct = direct.map(|again| ((again.line, again.column), told(None)));
    let called = held.calls.iter().filter_map(|call| {
        let through = methods.locks_again(call, &held.take, library)?;
        Some(((call.line, call.column), told(Some((call.name.as_str(), through)))))
    });
    direct.chain(called).collect()
}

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
            let again = facts.held.iter().flat_map(|held| taken_again(methods, held));
            let new = again.filter(|(at, _)| seen.insert(*at));
            out.extend(new.map(|(at, message)| finding(ID, file, at, message)));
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
