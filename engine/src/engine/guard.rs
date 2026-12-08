//! Keeps one bad file from ending a run. Work on one file runs inside `file`: a panic there loses that file's
//! results for that pass alone, and the caller is told to analyze the file itself. A stack overflow cannot be
//! caught, so every subcommand runs on threads with a large stack and files nested deeper than `NESTING_LIMIT`
//! are handed back before any walk recurses through them.
use std::panic::{AssertUnwindSafe, catch_unwind};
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
static TEST_PANIC: OnceLock<Option<String>> = OnceLock::new();

/// Takes `--slow-files <ms>` out of the arguments, quiets the panic hook for `TooDeep` and gives the worker pool the
/// large stack. Returns the arguments the subcommand reads.
pub fn start(args: Vec<String>) -> Result<Vec<String>, String> {
    let mut rest = Vec::with_capacity(args.len());
    let mut slow = None;
    let mut index = 0;
    while index < args.len() {
        if args[index] == "--slow-files" {
            index += 1;
            let limit = args.get(index).and_then(|value| value.parse::<u64>().ok()).ok_or("--slow-files needs a number of milliseconds")?;
            slow = Some(Duration::from_millis(limit));
        } else {
            rest.push(args[index].clone());
        }
        index += 1;
    }
    let _ = SLOW.set(slow);
    let earlier = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if !info.payload().is::<TooDeep>() {
            earlier(info);
        }
    }));
    rayon::ThreadPoolBuilder::new().stack_size(STACK).build_global().map_err(|problem| format!("no worker threads: {problem}"))?;
    Ok(rest)
}

/// Runs one pass over one file. A panic in `work` becomes the reason the caller is to analyze the file itself; the
/// pass and file are named on stderr. With `--slow-files`, a pass that took longer is named on stderr too.
pub fn file<R>(pass: &str, file: &str, work: impl FnOnce() -> R) -> Result<R, String> {
    let started = Instant::now();
    let result = catch_unwind(AssertUnwindSafe(|| {
        if test_panic().is_some_and(|marker| file.contains(marker)) {
            panic!("test panic on {file}");
        }
        work()
    }))
    .map_err(|payload| reason(payload.as_ref()));
    let took = started.elapsed();
    if SLOW.get().copied().flatten().is_some_and(|limit| took > limit) {
        eprintln!("nitpicker-engine: slow file: {} ms {pass} {file}", took.as_millis());
    }
    if let Err(reason) = &result {
        eprintln!("nitpicker-engine: {pass} left {file} to the caller: {reason}");
    }
    result
}

/// Runs `walk`, which may stop itself with `std::panic::panic_any(TooDeep)`; true when it did.
pub fn stopped_too_deep(walk: impl FnOnce()) -> bool {
    match catch_unwind(AssertUnwindSafe(walk)) {
        Ok(()) => false,
        Err(payload) if payload.is::<TooDeep>() => true,
        Err(payload) => std::panic::resume_unwind(payload),
    }
}

/// Whether a tree-sitter tree is at most `NESTING_LIMIT` levels deep, counted without recursion.
pub fn within_limit(tree: &tree_sitter::Tree) -> bool {
    let mut cursor = tree.walk();
    let mut depth = 0usize;
    loop {
        if cursor.goto_first_child() {
            depth += 1;
            if depth > NESTING_LIMIT {
                return false;
            }
            continue;
        }
        while !cursor.goto_next_sibling() {
            if !cursor.goto_parent() {
                return true;
            }
            depth -= 1;
        }
    }
}

fn reason(payload: &(dyn std::any::Any + Send)) -> String {
    let message = payload
        .downcast_ref::<&str>()
        .map(|text| text.to_string())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "no message".to_string());
    format!("the engine failed: {message}")
}

/// `NITPICKER_ENGINE_TEST_PANIC=<text>`: every pass panics on files whose path holds the text. For tests only.
fn test_panic() -> Option<&'static str> {
    TEST_PANIC.get_or_init(|| std::env::var("NITPICKER_ENGINE_TEST_PANIC").ok().filter(|marker| !marker.is_empty())).as_deref()
}
