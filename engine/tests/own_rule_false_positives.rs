use std::path::Path;
use std::process::Command;

fn lines_of(rule: &str, fixture: &str) -> Vec<u64> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let name = format!("nitpicker-engine-own-fp-{rule}-{fixture}-{}.json", std::process::id());
    let out = std::env::temp_dir().join(name);
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["--format", "legacy"])
        .arg(root.join("fixtures").join("own-rule-fp").join(fixture))
        .args(["--rules", "_XPath", "--out"])
        .arg(&out)
        .arg("--xpath-rules")
        .arg(root.join("rules").join("all.json"))
        .arg("--xpath-only")
        .arg(rule)
        .status()
        .expect("engine runs");
    assert!(status.success());
    let text = std::fs::read_to_string(&out).expect("report");
    let report: serde_json::Value = serde_json::from_str(&text).expect("json");
    let _ = std::fs::remove_file(&out);
    let findings = report["findings"].as_array().expect("findings");
    let mut lines: Vec<u64> = findings.iter().map(|finding| finding["line"].as_u64().expect("line")).collect();
    lines.sort_unstable();
    lines
}

/// `get()` guarded by `isPresent()` on a call result or a field chain, or by an earlier `&&` operand, or after an
/// early exit on `isEmpty()` of the same call, is not reported; an unguarded `get()`, a guard on another receiver, a
/// guard after the `get()`, a call with arguments and a call that moves on (`next()`) as the receiver still are.
#[test]
fn optional_get_accepts_guards_on_calls_fields_and_earlier_operands() {
    assert_eq!(lines_of("OptionalGet", "optional-get"), [36, 41, 46, 51, 57]);
}

/// A catch that calls a fallback or cleanup method, or ends the process through any `exit` or `halt` call, is real
/// handling and is not reported; a catch that only logs (also with a call inside the log arguments or through a
/// `log...` helper) and returns a default, directly or from a `...Default` method, is.
#[test]
fn a_catch_that_recovers_or_exits_is_not_reported() {
    assert_eq!(lines_of("CatchOnlyLogsOrReturnsDefault", "catch-recovery"), [40, 50, 60]);
}

/// A catch that records the failure (a listed failure sink, a field counter increment), parses (a JSON parse only
/// around a read) or only looks up with a default, is followed at once by an exiting null or empty check of the
/// `null`-initialised variable the `try` ends by assigning and the catch leaves alone, answers a positive check with
/// `false`, only cleans up (by receiver type), or falls back to the same call on another receiver is not reported
/// (#4046). The defects each one looks like still are: a parse or lookup that also writes, a JSON write, a broad catch
/// that answers `null` or an empty list (also through the null check), a local counter or a decrement, a missing file,
/// a check that only some callers make, that reads a reassigned variable or that a catch default makes dead, a `has...`
/// or `true` answer, a close that can flush or a business `cancel()`, cleanup after work, and an empty default or a
/// different call after the `try`.
#[test]
fn a_catch_whose_failure_is_handled_or_expected_is_not_reported() {
    assert_eq!(lines_of("CatchOnlyLogsOrReturnsDefault", "catch-shapes"), [64, 88, 125, 141, 171, 180, 197, 206, 223, 237]);
    assert_eq!(lines_of("CatchOnlyLogsOrReturnsDefault", "catch-twins"), [27, 39, 47, 56, 69, 86, 96, 110, 122, 139, 148]);
}

/// A catch whose only act besides logging is bumping a counter field of the class (and that returns nothing) is not
/// reported, nor is a `try` that only stops a meter or records a timing with no work. Still reported: a counter next to
/// a returned default or more work, a parameter or captured local of the field's name, a timer that runs work, and a
/// sentinel check whose branch answers with a stand-in instead of throwing.
#[test]
fn a_catch_that_only_counts_or_a_try_that_only_meters_is_not_reported() {
    assert_eq!(lines_of("CatchOnlyLogsOrReturnsDefault", "catch-counters"), [45, 54, 63, 73, 99, 116]);
}

/// A catch of `InterruptedException` that cancels the work itself (`shutdownNow()` on an executor, `cancel(true)` on
/// a future, as its first act and leaving every loop), sits in a loop that stops on a volatile boolean or
/// `AtomicBoolean` field another method sets to the value that ends it, or ends the `run()` loop of a `Thread` subclass (loop inside
/// the `try`, or a catch that returns or breaks out of it) is not reported (#4069). Still reported: a shutdown wait
/// that only logs, a cancel inside a loop on the interrupt flag, loops on the interrupt flag, on a flag nobody sets,
/// on a volatile collaborator, on a plain field or on a local of the flag's name, `cancel(true)` on something not a
/// future, `get()` in a completion callback (this rule cannot match the parameter to its future), a request path, a
/// `Runnable`'s `run()` loop and a one-shot `run()` of a `Thread`.
#[test]
fn an_interrupt_catch_on_a_shutdown_path_or_a_flag_loop_is_not_reported() {
    assert_eq!(lines_of("SwallowedInterrupt", "interrupts"), [52, 72, 105, 115, 125, 135, 146, 159, 168, 179, 256, 268]);
}

/// A cancel counts only as the catch's first act after logging, on the future or executor the `try` waits on, with no
/// loop left running (none around it, a return, or a break out of the one loop). A flag loop is skipped only when
/// another method writes the value that ends it and the catch stays in the loop. Still reported: a cancel in a loop
/// that runs on or behind a guard, after other work or on another future; flags only ever written to keep looping; a
/// flag-loop catch that returns; and a `Thread`'s `run()` that goes on after its loop or has no loop.
#[test]
fn an_interrupt_catch_cancels_only_the_awaited_work_and_leaves_every_loop() {
    assert_eq!(lines_of("SwallowedInterrupt", "interrupt-cancels"), [60, 72, 83, 91, 102, 119, 129, 139, 149, 169, 188, 201]);
}

/// A factory call without arguments, a one-argument setter and a client lifecycle or accessor call on a variable whose
/// type name ends in `Dao`, `Client` or `Connection` are not database or network calls; a lookup, a custom write and a
/// create call that takes the item still are.
#[test]
fn factories_setters_and_accessors_in_a_loop_are_not_io_calls() {
    assert_eq!(lines_of("IoCallInLoop", "loop-io"), [33, 34, 35]);
}

/// A value after a manual backslash escape (`"\\" + separator`) is escaped and is not reported; a separator from a
/// parameter and a value after an escaped backslash pair still are, and so is a whole pattern held in a variable named
/// `regex`, which the message sends to `Pattern.compile`.
#[test]
fn a_manually_escaped_value_is_not_reported() {
    assert_eq!(lines_of("UnquotedRegexValue", "regex-values"), [13, 13, 21, 25]);
}

/// A class that only stores, compares or hands on a context or bean factory is not a service locator; a class that
/// looks beans up through it, or keeps it in a static field for others to read, is reported on the field, parameter
/// or `Aware` interface as before.
#[test]
fn a_held_context_without_bean_lookups_is_not_a_service_locator() {
    assert_eq!(lines_of("SpringNoServiceLocator", "spring"), [31, 43, 44, 50, 55]);
}

/// A method-level `@RequestMapping` without `method` or with several methods accepts more verbs than the handler
/// needs, a state-changing handler then also answers GET, so every method-level `@RequestMapping` stays reported.
#[test]
fn every_method_level_request_mapping_is_reported() {
    assert_eq!(lines_of("SpringComposedMapping", "spring"), [10, 15, 20, 25, 30]);
}
