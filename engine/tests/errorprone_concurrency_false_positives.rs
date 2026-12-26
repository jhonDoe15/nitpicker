//! Concurrency checks hardened against false positives: InterruptedExceptionSwallowed (#4050) and
//! FutureReturnValueIgnored (#4063). Each fixture pairs the shapes no longer reported with the nearest real defect,
//! which still is. These depart from Error Prone on purpose (see the known differences in
//! docs/java-preset/error-prone-and-nullaway.md).
#[path = "support/errorprone_lines.rs"]
mod errorprone_lines;

use std::path::Path;
use std::process::Command;

/// The line and message of each finding of `check` in the fixture file `file`, sorted by line.
fn findings(check: &str, file: &str) -> Vec<(u64, String)> {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/errorprone-concurrency");
    // Two tests read the same check from different files at once, so the report path names the file too.
    let out = std::env::temp_dir().join(format!(
        "nitpicker-ep-concurrency-{}-{check}-{file}.json",
        std::process::id()
    ));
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
    let ours = listed
        .iter()
        .filter(|finding| finding["rule"] == check && finding["file"].as_str().is_some_and(|at| at.ends_with(file)));
    let mut found: Vec<(u64, String)> = ours
        .map(|finding| {
            (
                finding["line"].as_u64().unwrap_or_default(),
                finding["message"].as_str().unwrap_or_default().to_string(),
            )
        })
        .collect();
    found.sort();
    if !status.success() {
        found.push((0, "the engine failed".to_string()));
    }
    found
}

/// A catch that first cancels the work it waits on and leaves every loop, `get()` on the
/// very future a completion callback was handed, the interrupt ending a `Thread`'s `run()` loop and a `throws
/// Exception` declaration are not reported (#4050). Still reported: a one-shot catch, a cancel only on timeout, a
/// cancel inside a loop on the interrupt flag, a callback waiting on another or a nested future or on a resource, a
/// local flag, `cancel(true)` on something not a future, a `Runnable`'s `run()` loop and a one-shot `run()`. A catch
/// that stays in a loop says what that costs (the interrupt flag, a flag of its own, no way out, items); one that
/// leaves the loop does not.
#[test]
fn interrupted_exception_swallowed_skips_harmless_catches_and_ranks_loops() {
    let found = findings("InterruptedExceptionSwallowed", "Interrupts.java");
    let lines: Vec<u64> = found.iter().map(|(line, _)| *line).collect();
    assert_eq!(
        lines,
        vec![
            37, 52, 65, 85, 95, 105, 115, 124, 133, 142, 151, 160, 170, 180, 192, 242, 251
        ]
    );
    let said = |line: u64, text: &str| found.iter().any(|(at, message)| *at == line && message.contains(text));
    assert!(said(65, "stops on the interrupt flag") && said(142, "stops on the interrupt flag"));
    assert!(said(115, "flag of its own") && said(124, "flag of its own") && said(133, "flag of its own"));
    assert!(said(151, "no other way to stop"));
    assert!(said(170, "loop over items"));
    assert!(!said(37, "loop") && !said(160, "loop"));
}

/// A cancel skips the report only as the catch's first act after logging, on the work the `try` waits on, with no
/// loop left running. A cancel in a loop that runs on, behind a guard, after other work or on another future is still
/// reported, as is a `Thread`'s `run()` that goes on after its loop or has none.
#[test]
fn interrupted_exception_swallowed_counts_a_cancel_only_of_the_awaited_work() {
    let found = findings("InterruptedExceptionSwallowed", "InterruptCancels.java");
    let lines: Vec<u64> = found.iter().map(|(line, _)| *line).collect();
    assert_eq!(lines, vec![51, 63, 74, 82, 93, 112, 131, 144]);
}

/// A dropped future of a task (lambda or anonymous class) submitted to an executor that catches `Exception` or
/// `Throwable` and only records it, or of a call handed a callback that reads its `Throwable` parameter, is not
/// reported (#4063). Still reported: the same guarded lambda on a `thenAccept` stage (its future carries the upstream
/// failure), a narrower catch, a rethrow, a catch that does more work, work outside the `try` (also in an anonymous
/// class), a callback that never reads the failure and a plain `thenAccept`.
#[test]
fn future_return_value_ignored_skips_tasks_and_callbacks_that_handle_the_failure() {
    let found = findings("FutureReturnValueIgnored", "DroppedFutures.java");
    let lines: Vec<u64> = found.iter().map(|(line, _)| *line).collect();
    assert_eq!(lines, vec![31, 51, 61, 71, 82, 103, 107, 124]);
}

const PLAY_JOB: &str = "package play.jobs;

public class Job<V> {
  public void doJob() {}
  public java.util.concurrent.Future<V> now() { return null; }
  public java.util.concurrent.Future<V> in(int seconds) { return null; }
  public V call() { return null; }
  public void onException(Throwable e) {}
}
";

const LAUNCHES: &str = "package e;

import java.util.concurrent.Future;

class ReportJob extends play.jobs.Job<String> {}

class OwnJob extends play.jobs.Job<String> {
  @Override
  public Future<String> now() { return null; }
}

class SilentJob extends play.jobs.Job<String> {
  @Override
  public void onException(Throwable e) {}
}

class Mailer {
  Future<String> now() { return null; }
}

class T {
  void launch(ReportJob job) {
    new ReportJob().now();
    job.in(5);
    new OwnJob().now();
    new Mailer().now();
    new SilentJob().now();
    new play.jobs.Job<String>() {
      public void onException(Throwable e) {}
    }.in(3);
  }
}
";

/// `now()` and `in(..)` of a Play `Job` are not reported (#4063), as its `call()` logs every failure. Still reported:
/// a `now()` a job redeclares, one of a class that is no Play job, and jobs that handle their own exceptions.
#[test]
fn future_return_value_ignored_skips_play_job_launches() {
    let files = [("play/jobs/Job.java", PLAY_JOB), ("e/T.java", LAUNCHES)];
    assert_eq!(
        errorprone_lines::lines("FutureReturnValueIgnored", &files, &[]),
        vec![25, 26, 27, 30]
    );
}
