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

/// A future whose wait is bounded by something the code shows is not reported: a timeout in the receiver chain
/// whose argument is a positive decimal number, or a duration string, written at the call site, followed only by
/// the stage that sends the request (directly or through a local assigned once), an earlier
/// `play.mvc.Controller.await` of the same local or parameter, declared once and never assigned, in an enclosing
/// block, and the future handed to its own `onRedeem` or `addListener` callback. Still reported: an async HTTP
/// client future, a disabled (`-1`) or zero timeout, also as `0x0`/`0b0`, a timeout through any name (a same-file
/// constant, a static import, an inherited or interface constant, a record component), a computed timeout, an
/// unbounded stage after the timeout, a JDK `HttpClient` future, an `await` of another future, of a getter result,
/// in a branch, after the `get()`, followed by a reassignment, of a field (replaced through `this.`, in another
/// method, or shadowed by a later local, a loop or a lambda parameter), or declared by the class, an enum or a
/// project base class, another future in a callback, a listener on a source that is not the future, a listener
/// parameter reassigned before the `get()`, a `whenComplete` value, a timeout only inside the submitted task, a
/// bounded local replaced later, a future from a loop lambda, a latch counted down by tasks and a nested wait on
/// the same pool.
#[test]
fn a_wait_bounded_by_a_visible_timeout_an_await_or_its_callback_is_not_reported() {
    assert_eq!(
        lines_of("UnboundedWait", "waits"),
        [8, 19, 21, 22, 25, 28, 29, 34, 42, 42, 51, 52, 57, 59, 64, 64, 68, 70, 76, 86, 96, 114, 118, 118, 124, 130, 138, 146, 154, 158, 163, 171, 175, 179, 199, 210, 218, 222]
    );
}
