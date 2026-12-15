//! Concurrency checks hardened against false positives: InterruptedExceptionSwallowed (#4050) and
//! FutureReturnValueIgnored (#4063). Each fixture pairs the shapes no longer reported with the nearest real defect,
//! which still is. These depart from Error Prone on purpose (see the known differences in
//! docs/java-preset/error-prone-and-nullaway.md).
use std::path::Path;
use std::process::Command;

/// The line and message of each finding of `check` in the fixture file `file`, sorted by line.
fn findings(check: &str, file: &str) -> Vec<(u64, String)> {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/errorprone-concurrency");
    let out = std::env::temp_dir().join(format!("nitpicker-ep-concurrency-{}-{check}.json", std::process::id()));
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(&fixtures)
        .args(["--rules", "_ErrorProne", "--out"])
        .arg(&out)
        .args(["--errorprone-only", check])
        .status()
        .expect("engine runs");
    let text = std::fs::read_to_string(&out).unwrap_or_default();
    let _ = std::fs::remove_file(&out);
    let report: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
    let listed = report["findings"].as_array().cloned().unwrap_or_default();
    let ours = listed.iter().filter(|finding| finding["rule"] == check && finding["file"].as_str().is_some_and(|at| at.ends_with(file)));
    let mut found: Vec<(u64, String)> = ours
        .map(|finding| (finding["line"].as_u64().unwrap_or_default(), finding["message"].as_str().unwrap_or_default().to_string()))
        .collect();
    found.sort();
    if !status.success() {
        found.push((0, "the engine failed".to_string()));
    }
    found
}

/// The catches the `SwallowedInterrupt` PMD rule also leaves alone (cancelling an executor or future, `get()` on the
/// future a completion callback was handed, a loop on a volatile or atomic stop flag of its own, the interrupt ending a
/// `Thread`'s `run()` loop) and a `throws Exception` declaration are not reported (#4050). Still reported: a one-shot
/// catch, a callback waiting on another future, a loop on a local flag, `cancel(true)` on something not a future, a
/// `Runnable`'s `run()` loop and loops that stop only on the interrupt, never or after their items; the loops say what
/// it costs.
#[test]
fn interrupted_exception_swallowed_skips_harmless_catches_and_ranks_loops() {
    let found = findings("InterruptedExceptionSwallowed", "Interrupts.java");
    let lines: Vec<u64> = found.iter().map(|(line, _)| *line).collect();
    assert_eq!(lines, vec![26, 52, 80, 89, 98, 108, 120, 142, 151]);
    let said = |line: u64, text: &str| found.iter().any(|(at, message)| *at == line && message.contains(text));
    assert!(said(80, "stops on the interrupt flag"));
    assert!(said(89, "no other way to stop"));
    assert!(said(98, "loop over items"));
    assert!(!said(26, "loop"));
}

/// A dropped future of a call handed a task that catches `Exception` or `Throwable` and throws nothing on, or a
/// callback that reads its `Throwable` parameter, is not reported (#4063); a narrower catch, a rethrow, a catch that
/// does more work, work outside the `try`, a callback that never reads the failure and `thenAccept`, which drops the
/// failure, still are.
#[test]
fn future_return_value_ignored_skips_tasks_and_callbacks_that_handle_the_failure() {
    let found = findings("FutureReturnValueIgnored", "Futures.java");
    let lines: Vec<u64> = found.iter().map(|(line, _)| *line).collect();
    assert_eq!(lines, vec![40, 50, 60, 71, 92, 96]);
}
