//! Keeps one bad file from ending a run. Work on one file runs inside `file`: a panic there loses that file's
//! results for that pass alone, and the caller is told to analyze the file itself. A stack overflow cannot be
//! caught, so every subcommand runs on threads with a large stack and files nested deeper than `NESTING_LIMIT`
//! are handed back before any walk recurses through them.
use std::cell::RefCell;
use std::io::Write;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

/// The stack of the main work thread and of every worker. Only the part that is used takes memory.
pub const STACK: usize = 512 << 20;

/// The deepest nesting, in tree levels, a file may have. Generated sources reach a few thousand levels (one string
/// built from thousands of pieces); hand-written code stays far below. The walks over a tree recurse once per level,
/// and this depth stays well inside `STACK`.
pub const NESTING_LIMIT: usize = 20_000;

/// The reason given for a file deeper than `NESTING_LIMIT`.
pub const TOO_DEEP: &str = "too deeply nested";

/// The payload of the panic that stops a depth walk at `NESTING_LIMIT`; the panic hook stays quiet about it.
pub struct TooDeep;

static SLOW: OnceLock<Option<Duration>> = OnceLock::new();

thread_local! {
    static CRASH_LOG: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
}

/// Records the crashes of this thread in `log` instead of the file the process's environment names: a session serves
/// callers that each have their own.
pub fn log_crashes_to(log: Option<PathBuf>) {
    CRASH_LOG.with(|current| *current.borrow_mut() = log);
}

/// Reads `--slow-files <ms>`, quiets the panic hook for `TooDeep` and gives the worker pool the large stack.
pub fn start() -> Result<(), String> {
    let slow = match super::settings::text("--slow-files") {
        Some(limit) => Some(Duration::from_millis(
            limit
                .parse::<u64>()
                .map_err(|_| "--slow-files needs a number of milliseconds")?,
        )),
        None => None,
    };
    let _ = SLOW.set(slow);
    let earlier = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if !info.payload().is::<TooDeep>() && !super::stop::is_stop(info.payload()) {
            earlier(info);
        }
    }));
    rayon::ThreadPoolBuilder::new()
        .stack_size(STACK)
        .build_global()
        .map_err(|problem| format!("no worker threads: {problem}"))
}

/// Runs one pass over one file. A panic in `work` becomes the reason the caller is to analyze the file itself; the
/// pass and file are named on stderr. With `--slow-files`, a pass that took longer is named on stderr too.
pub fn file<R>(pass: &str, file: &str, work: impl FnOnce() -> R) -> Result<R, String> {
    super::cancel::before_file();
    let started = Instant::now();
    let result = caught(|| {
        assert!(
            !test_panic().is_some_and(|marker| file.contains(marker)),
            "test panic on {file}"
        );
        work()
    });
    let took = started.elapsed();
    if SLOW.get().copied().flatten().is_some_and(|limit| took > limit) {
        eprintln!("nitpicker-engine: slow file: {} ms {pass} {file}", took.as_millis());
    }
    if let Err(reason) = &result {
        eprintln!("nitpicker-engine: {pass} left {file} to the caller: {reason}");
        record_crash(pass, file, reason);
    }
    result
}

/// Runs work that the caller reports itself when it panics: the reason of the panic comes back.
pub fn caught<R>(work: impl FnOnce() -> R) -> Result<R, String> {
    catch_unwind(AssertUnwindSafe(work)).map_err(|payload| {
        if super::stop::is_stop(payload.as_ref()) {
            std::panic::resume_unwind(payload)
        }
        reason(payload.as_ref())
    })
}

/// Appends the crash to the file named by `NITPICKER_ENGINE_CRASHES`, where nitpicker reads it into its report: a
/// caller that drops the file would otherwise say nothing about it.
fn record_crash(pass: &str, file: &str, reason: &str) {
    let asked = CRASH_LOG.with(|current| current.borrow().clone());
    let Some(log) = asked.or_else(|| std::env::var_os("NITPICKER_ENGINE_CRASHES").map(PathBuf::from)) else {
        return;
    };
    let line = format!(
        "{}\n",
        serde_json::json!({ "pass": pass, "file": file, "reason": reason })
    );
    let written = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&log)
        .and_then(|mut out| out.write_all(line.as_bytes()));
    if let Err(problem) = written {
        eprintln!("nitpicker-engine: cannot record the crash on {file}: {problem}");
    }
}

/// Runs `walk`, which may stop itself with `std::panic::panic_any(TooDeep)`; true when it did.
pub fn stopped_too_deep(walk: impl FnOnce()) -> bool {
    match catch_unwind(AssertUnwindSafe(walk)) {
        Ok(()) => false,
        Err(payload) if payload.is::<TooDeep>() => true,
        Err(payload) => std::panic::resume_unwind(payload),
    }
}

/// Whether a syntax tree is at most `NESTING_LIMIT` levels deep.
pub fn within_limit(tree: &tree_sitter::Tree) -> bool {
    tree.depth() <= NESTING_LIMIT
}

pub(super) fn reason(payload: &(dyn std::any::Any + Send)) -> String {
    let message = payload
        .downcast_ref::<&str>()
        .map(ToString::to_string)
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "no message".to_string());
    format!("the engine failed: {message}")
}

/// `--debug test-panic=<text>`: every pass panics on files whose path holds the text. For tests only.
fn test_panic() -> Option<&'static str> {
    super::settings::debug_value("test-panic").filter(|marker| !marker.is_empty())
}
