//! The typed rules of one call on several compilers at once. A compiler answers one question at a time, so on a large
//! project one session leaves every other core idle. Each session loads the whole project and lints the next run of
//! neighbouring files until none is left; a file's findings do not depend on the session that linted it.
use super::types::Types;
use crate::engine::guard;
use crate::typescript::rules::{Listed, Reported, Selection, lint_file, unparsed, without_types};
use std::cell::RefCell;
use std::num::NonZeroUsize;
use std::path::Path;
use std::sync::PoisonError;
use std::sync::{Mutex, OnceLock};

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
        self.0.lock().unwrap_or_else(PoisonError::into_inner).next()
    }
}

/// The typed rules' findings on the files, one file after another against one compiler session.
pub fn typed_findings(files: &[&Listed], selection: &Selection, types: &RefCell<Types>) -> Vec<Reported> {
    let (findings, _) = findings_until_failure(files, selection, types);
    trace_round_trips(types);
    findings
}

/// `typed_findings`, and why the session can take no more files. A panic can leave it half way through a request, and a
/// compiler that stopped answers nothing, which reads like a file without findings: that file and the ones after it get
/// a `!types` row.
fn findings_until_failure(
    files: &[&Listed],
    selection: &Selection,
    types: &RefCell<Types>,
) -> (Vec<Reported>, Option<String>) {
    let mut findings = Vec::new();
    let mut failed: Option<String> = None;
    for file in files {
        if let Some(reason) = &failed {
            findings.extend(unparsed(&file.display, "!types", reason));
            continue;
        }
        let typed = || {
            lint_file(
                &file.path,
                &file.display,
                &file.settings,
                (&selection.names, &selection.typed, true),
                Some(types),
            )
        };
        let linted = guard::file("typescript-lint types", &file.display, typed);
        let answered = types
            .try_borrow_mut()
            .is_ok_and(|mut types| types.session.server.channel.is_usable());
        match linted.and_then(|found| {
            if answered {
                Ok(found)
            } else {
                Err("the compiler stopped answering".to_string())
            }
        }) {
            Ok(found) => findings.extend(found),
            Err(reason) => {
                findings.extend(unparsed(&file.display, "!types", &reason));
                failed = Some(format!("the compiler session was left unusable on {}", file.display));
            }
        }
    }
    (findings, failed)
}

fn trace_round_trips(types: &RefCell<Types>) {
    if crate::engine::settings::debugging("trace") {
        eprintln!(
            "compiler round trips: {}",
            types.borrow().session.server.channel.round_trips
        );
    }
}

/// Lints runs of files on one session until none waits, or until a file leaves the session unusable, which it notes in
/// `failure`.
fn worked(waiting: &Waiting, selection: &Selection, types: Types, failure: &OnceLock<String>) -> Vec<Reported> {
    let types = RefCell::new(types);
    let mut findings = Vec::new();
    while let Some(files) = waiting.next() {
        let (found, failed) = findings_until_failure(files, selection, &types);
        findings.extend(found);
        if let Some(reason) = failed {
            let _ = failure.set(reason);
            break;
        }
    }
    trace_round_trips(&types);
    findings
}

/// The number that `--typed-sessions` gives.
pub fn count(given: &str) -> Result<usize, &'static str> {
    given
        .parse::<NonZeroUsize>()
        .map(NonZeroUsize::get)
        .map_err(|_| "--typed-sessions needs a number above zero")
}

/// The typed rules' findings from up to `sessions` compilers. A session that does not open, or that a file breaks,
/// leaves its share to the others; files that no session is left for get a `!types` row that says why.
pub fn findings(
    files: &[&Listed],
    selection: &Selection,
    (compiler, project): (&Path, &str),
    sessions: usize,
) -> Vec<Reported> {
    let (waiting, failure) = (Waiting::of(files), OnceLock::new());
    let session = || match Types::open(compiler, project) {
        Ok(types) => worked(&waiting, selection, types, &failure),
        Err(reason) => {
            eprintln!("types unavailable: {reason}");
            Vec::new()
        }
    };
    let useful = sessions.clamp(1, files.len().div_ceil(FILES_AT_ONCE).max(1));
    let mut findings = std::thread::scope(|scope| {
        let others: Vec<_> = (1..useful)
            .filter_map(|_| {
                std::thread::Builder::new()
                    .stack_size(guard::STACK)
                    .spawn_scoped(scope, session)
                    .ok()
            })
            .collect();
        let mut findings = session();
        for other in others {
            findings.extend(
                other
                    .join()
                    .unwrap_or_else(|payload| std::panic::resume_unwind(payload)),
            );
        }
        findings
    });
    let reason = failure.get().map_or(NOT_OPENED, String::as_str);
    while let Some(left) = waiting.next() {
        findings.extend(without_types(left, reason));
    }
    findings
}
