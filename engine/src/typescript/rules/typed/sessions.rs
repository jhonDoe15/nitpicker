//! The typed rules of one call on several compilers at once. A compiler answers one question at a time, so on a large
//! project one session leaves every other core idle. Each session loads the whole project and lints the next run of
//! neighbouring files until none is left, those it has type checked before any others; a file's findings do not depend on
//! the session that linted it.
use super::effects::store::Common;
use super::type_check::{Checked, Share, TypeCheck};
use super::types::{Types, compiler_path};
use crate::engine::guard;
use crate::typescript::rules::{Listed, Reported, Selection, lint_typed};
use crate::typescript::types::session::Session;
use std::cell::RefCell;
use std::num::NonZeroUsize;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::path::Path;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

/// How many neighbouring files a session takes at once: enough to reuse what it learned about their folder, few
/// enough that no session is left with much more work than the others.
const FILES_AT_ONCE: usize = 32;

/// Why the files of a project without types go back to the plugin rules.
pub const NOT_OPENED: &str = "the TypeScript 7 compiler did not open the project";

/// The files to lint, in their order, and which of them a session has taken.
struct Waiting<'f, 'l> {
    files: &'f [&'l Listed],
    taken: Vec<AtomicBool>,
    /// Where the next run of files starts for a session that has none of its own left.
    next: AtomicUsize,
}

/// Files, and the rules to lint them with.
pub type Work<'w> = (&'w [&'w Listed], &'w Selection);

impl<'f, 'l> Waiting<'f, 'l> {
    fn of(files: &'f [&'l Listed]) -> Waiting<'f, 'l> {
        Waiting {
            files,
            taken: files.iter().map(|_| AtomicBool::new(false)).collect(),
            next: AtomicUsize::new(0),
        }
    }

    /// The places of the files a session has checked. Its checker knows nearly all of their types, and any other one
    /// would have to find them again.
    fn own(&self, checked: &Checked) -> std::vec::IntoIter<usize> {
        let is_own = |place: &usize| !checked.is_empty() && checked.contains(&compiler_path(&self.files[*place].path));
        (0..self.files.len()).filter(is_own).collect::<Vec<_>>().into_iter()
    }

    fn taken(&self, places: impl Iterator<Item = usize>) -> Vec<&'l Listed> {
        let is_free = |place: &usize| !self.taken[*place].swap(true, Ordering::Relaxed);
        let free = places.filter(is_free).take(FILES_AT_ONCE);
        free.map(|place| self.files[place]).collect()
    }

    /// The next files for a session: those of its `own` that are left, and then what the others have not come to.
    fn next(&self, own: &mut std::vec::IntoIter<usize>) -> Option<Vec<&'l Listed>> {
        let mine = self.taken(own.by_ref());
        if !mine.is_empty() {
            return Some(mine);
        }
        loop {
            let start = self.next.fetch_add(FILES_AT_ONCE, Ordering::Relaxed);
            if start >= self.files.len() {
                return None;
            }
            let left = self.taken(start..self.files.len().min(start + FILES_AT_ONCE));
            if !left.is_empty() {
                return Some(left);
            }
        }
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
            findings.extend(selection.without_types(&[file], reason));
            continue;
        }
        let typed = || lint_typed(file, selection, types);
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
                findings.extend(selection.without_types(&[file], &reason));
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
/// `failure`. A session that is still good for questions is left in `open`.
fn worked(
    waiting: &Waiting,
    selection: &Selection,
    ((types, checked), open): ((Types, Checked), &mut Option<Session>),
    failure: &OnceLock<String>,
) -> Vec<Reported> {
    let types = RefCell::new(types);
    let mut own = waiting.own(&checked);
    let mut findings = Vec::new();
    while let Some(files) = waiting.next(&mut own) {
        let (found, failed) = findings_until_failure(&files, selection, &types);
        findings.extend(found);
        if let Some(reason) = failed {
            let _ = failure.set(reason);
            trace_round_trips(&types);
            return findings;
        }
    }
    trace_round_trips(&types);
    *open = Some(types.into_inner().into_session());
    findings
}

/// The number that `--typed-sessions` gives.
pub fn count(given: &str) -> Result<usize, &'static str> {
    given
        .parse::<NonZeroUsize>()
        .map(NonZeroUsize::get)
        .map_err(|_| "--typed-sessions needs a number above zero")
}

/// A session that has checked its share of the files, when the call type checks the project too, and those files. A
/// check that breaks off leaves the checker half way through a file, so the rules get a new one.
fn opened((compiler, project): (&Path, &str), share: Option<Share>) -> Result<(Types, Checked), String> {
    let mut types = Types::open(compiler, project)?;
    let Some(share) = share else {
        return Ok((types, Checked::default()));
    };
    if let Some(checked) = share.check(&mut types) {
        return Ok((types, checked));
    }
    drop(types);
    Types::open(compiler, project).map(|types| (types, Checked::default()))
}

/// Tells the sessions that wait on `known` what `work` found. When it panics they hear of no work, because nothing else
/// would end their wait, and the panic goes on.
fn announce<Work>(known: &OnceLock<Option<Work>>, work: impl FnOnce() -> Option<Work>) {
    let found = catch_unwind(AssertUnwindSafe(work));
    let (work, panic) = found.map_or_else(|payload| (None, Some(payload)), |work| (work, None));
    let _ = known.set(work);
    if let Some(payload) = panic {
        resume_unwind(payload);
    }
}

/// How many of the allowed sessions a number of files keeps busy.
pub fn useful(sessions: usize, files: usize) -> usize {
    sessions.clamp(1, files.div_ceil(FILES_AT_ONCE).max(1))
}

/// The typed rules' findings from `sessions` compilers. A session that does not open, or that a file breaks, leaves
/// its share to the others; files that no session is left for get a `!types` row that says why. The sessions open the
/// project, and check their shares of it, while `work` is still finding out what to lint. One session comes back open,
/// for a caller that has questions left, unless a file broke it.
pub fn findings<'w>(
    work: impl FnOnce() -> Option<Work<'w>> + Send,
    program: (&Path, &str),
    sessions: usize,
    type_check: Option<&TypeCheck>,
) -> (Vec<Reported>, Option<Session>) {
    let known: OnceLock<Option<(Waiting, &Selection)>> = OnceLock::new();
    let failure = OnceLock::new();
    let common = Common::default();
    let session = |share: Option<Share>, open: &mut Option<Session>| match opened(program, share) {
        Ok((types, checked)) => match known.wait() {
            Some((waiting, selection)) => {
                let types = types.sharing(&common);
                worked(waiting, selection, ((types, checked), open), &failure)
            }
            None => Vec::new(),
        },
        Err(reason) => {
            eprintln!("types unavailable: {reason}");
            Vec::new()
        }
    };
    let (shares, shared) = type_check.map(|check| (check, check.shares(sessions))).map_or_else(
        || (Vec::new(), None),
        |(check, (shares, shared))| (shares, Some((check, shared))),
    );
    let mut shares = shares.into_iter();
    let first = shares.next();
    let (session, known) = (&session, &known);
    let mut open = None;
    let mut findings = std::thread::scope(|scope| {
        let thread = || std::thread::Builder::new().stack_size(guard::STACK);
        let listed = || {
            announce(known, || {
                work().map(|(files, selection)| (Waiting::of(files), selection))
            })
        };
        let listing = thread().spawn_scoped(scope, listed);
        listing.expect("a thread that reads what to lint");
        let others: Vec<_> = (1..sessions)
            .filter_map(|_| {
                let share = shares.next();
                thread().spawn_scoped(scope, move || session(share, &mut None)).ok()
            })
            .collect();
        if let Some((check, shared)) = shared {
            let _ = thread().spawn_scoped(scope, move || check.answer(shared));
        }
        let mut findings = session(first, &mut open);
        for other in others {
            findings.extend(other.join().unwrap_or_else(|payload| resume_unwind(payload)));
        }
        findings
    });
    let reason = failure.get().map_or(NOT_OPENED, String::as_str);
    if let Some((waiting, selection)) = known.wait() {
        while let Some(left) = waiting.next(&mut Vec::new().into_iter()) {
            findings.extend(selection.without_types(&left, reason));
        }
    }
    (findings, open)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn listed(count: usize) -> Vec<Listed> {
        let file = |index: usize| Listed {
            path: format!("/src/{index}.ts"),
            display: index.to_string(),
            settings: Vec::new(),
        };
        (0..count).map(file).collect()
    }

    fn numbers(files: Option<Vec<&Listed>>) -> Vec<usize> {
        let numbers = files.into_iter().flatten().map(|file| file.display.parse());
        numbers.collect::<Result<_, _>>().expect("numbers")
    }

    #[test]
    fn a_session_lints_what_it_checked_before_it_helps_the_others() {
        let files = listed(FILES_AT_ONCE * 2 + 6);
        let files: Vec<&Listed> = files.iter().collect();
        let waiting = Waiting::of(&files);
        let checked = Checked::from_iter(["/src/3.ts", "/src/40.ts", "/src/elsewhere.ts"].map(compiler_path));
        let mut own = waiting.own(&checked);
        assert_eq!(numbers(waiting.next(&mut own)), [3, 40]);
        let mut other = waiting.own(&Checked::default());
        let first: Vec<usize> = (0..FILES_AT_ONCE).filter(|place| *place != 3).collect();
        assert_eq!(numbers(waiting.next(&mut other)), first);
        let second: Vec<usize> = (FILES_AT_ONCE..FILES_AT_ONCE * 2)
            .filter(|place| *place != 40)
            .collect();
        assert_eq!(numbers(waiting.next(&mut own)), second);
        assert_eq!(numbers(waiting.next(&mut own)).len(), 6);
        assert!(waiting.next(&mut own).is_none() && waiting.next(&mut other).is_none());
    }

    #[test]
    fn sessions_stop_waiting_when_finding_the_work_panics() {
        let known: OnceLock<Option<u8>> = OnceLock::new();
        let announced = catch_unwind(AssertUnwindSafe(|| announce(&known, || panic!("no work"))));
        assert!(announced.is_err());
        assert_eq!(known.get(), Some(&None));
    }
}
