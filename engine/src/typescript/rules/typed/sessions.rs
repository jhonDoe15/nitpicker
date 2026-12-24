//! The typed rules of one call on several compilers at once. A compiler answers one question at a time, so on a large
//! project one session leaves every other core idle. Each session loads the whole project and lints the next run of
//! neighbouring files until none is left; a file's findings do not depend on the session that linted it.
use super::types::Types;
use crate::engine::guard;
use crate::typescript::rules::{self, Listed, Reported, Selection};
use std::cell::RefCell;
use std::path::Path;
use std::sync::Mutex;

/// How many neighbouring files a session takes at once: enough to reuse what it learned about their folder, few
/// enough that no session is left with much more work than the others.
const FILES_AT_ONCE: usize = 32;

/// Why the files of a project without types go back to the plugin rules.
pub const NOT_OPENED: &str = "the TypeScript 7 compiler did not open the project";

/// The files no session has taken yet, in their order.
struct Waiting<'f, 'l>(Mutex<std::slice::Chunks<'f, &'l Listed>>);

impl<'f, 'l> Waiting<'f, 'l> {
    fn of(files: &'f [&'l Listed]) -> Waiting<'f, 'l> {
        Waiting(Mutex::new(files.chunks(FILES_AT_ONCE)))
    }

    fn next(&self) -> Option<&'f [&'l Listed]> {
        self.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner).next()
    }
}

/// Lints runs of files on one session until none waits, or until a file leaves the session unusable.
fn worked(waiting: &Waiting, selection: &Selection, types: Types) -> Vec<Reported> {
    let types = RefCell::new(types);
    let mut findings = Vec::new();
    while let Some(files) = waiting.next() {
        let (found, usable) = rules::typed_findings_until_failure(files, selection, &types);
        findings.extend(found);
        if !usable {
            break;
        }
    }
    rules::trace_round_trips(&types);
    findings
}

/// The typed rules' findings from up to `sessions` compilers. A session that does not open, or that a file breaks,
/// leaves its share to the others; files that no session is left for get a `!types` row.
pub fn findings(files: &[&Listed], selection: &Selection, (compiler, project): (&Path, &str), sessions: usize) -> Vec<Reported> {
    let waiting = Waiting::of(files);
    let session = || match Types::open(compiler, project) {
        Ok(types) => worked(&waiting, selection, types),
        Err(reason) => {
            eprintln!("types unavailable: {reason}");
            Vec::new()
        }
    };
    let useful = sessions.clamp(1, files.len().div_ceil(FILES_AT_ONCE).max(1));
    let mut findings = std::thread::scope(|scope| {
        let others: Vec<_> = (1..useful)
            .filter_map(|_| std::thread::Builder::new().stack_size(guard::STACK).spawn_scoped(scope, &session).ok())
            .collect();
        let mut findings = session();
        for other in others {
            findings.extend(other.join().unwrap_or_else(|payload| std::panic::resume_unwind(payload)));
        }
        findings
    });
    while let Some(left) = waiting.next() {
        findings.extend(rules::without_types(left, NOT_OPENED));
    }
    findings
}
