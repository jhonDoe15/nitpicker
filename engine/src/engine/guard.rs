//! Keeps one bad file from ending a run. Work on one file runs inside `file`: a panic there loses that file's
//! results for that pass alone, and the caller is told to analyze the file itself.
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::OnceLock;

static TEST_PANIC: OnceLock<Option<String>> = OnceLock::new();

/// Runs one pass over one file. A panic in `work` becomes the reason the caller is to analyze the file itself; the
/// pass and file are named on stderr.
pub fn file<R>(pass: &str, file: &str, work: impl FnOnce() -> R) -> Result<R, String> {
    let result = catch_unwind(AssertUnwindSafe(|| {
        if test_panic().is_some_and(|marker| file.contains(marker)) {
            panic!("test panic on {file}");
        }
        work()
    }))
    .map_err(|payload| reason(payload.as_ref()));
    if let Err(reason) = &result {
        eprintln!("nitpicker-engine: {pass} left {file} to the caller: {reason}");
    }
    result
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
