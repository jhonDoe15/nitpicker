//! Error Prone checks hardened against the false positives of #4076, #4077 and #4082: each fixture pairs the shapes no
//! longer reported with the nearest real defects, which still are. These depart from Error Prone on purpose (see the
//! known differences in docs/java-preset/error-prone-and-nullaway.md). The #4065 fixture pins what stays reported.
use std::path::Path;
use std::process::Command;

/// The sorted lines the engine reports for one check on a fixture folder under `fixtures/errorprone-fp`. A run that
/// fails or writes no report yields no lines, which no test expects.
fn lines(check: &str, fixture: &str, flags: &[&str]) -> Vec<u64> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures").join("errorprone-fp").join(fixture);
    let out = std::env::temp_dir().join(format!("nitpicker-ep-value-fp-{}-{fixture}-{}.json", std::process::id(), flags.len()));
    let ran = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(&root)
        .args(["--rules", "_ErrorProne", "--out"])
        .arg(&out)
        .args(["--errorprone-only", check])
        .args(flags)
        .status()
        .is_ok_and(|status| status.success());
    let text = if ran { std::fs::read_to_string(&out).unwrap_or_default() } else { String::new() };
    let _ = std::fs::remove_file(&out);
    let report: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
    let mut found: Vec<u64> = report["findings"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|finding| finding["rule"] == check)
        .filter_map(|finding| finding["line"].as_u64())
        .collect();
    found.sort_unstable();
    found
}

/// The rule and line of every Error Prone and SpotBugs finding on `wanted` lines of a fixture, every check running, so
/// a test sees a line one rule stops reporting come back under another rule's name.
fn rules_on(fixture: &str, wanted: &[u64], exact: bool) -> Vec<(String, u64)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures").join("errorprone-fp").join(fixture);
    let out = std::env::temp_dir().join(format!("nitpicker-ep-value-fp-{}-{fixture}-all-{exact}.json", std::process::id()));
    let mode: &[&str] = if exact { &["--spotbugs-exact"] } else { &[] };
    let ran = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine")).arg(&root).args(["--rules", "_ErrorProne,_SpotBugs", "--out"]).arg(&out).args(mode).status();
    let text = if ran.is_ok_and(|status| status.success()) { std::fs::read_to_string(&out).unwrap_or_default() } else { String::new() };
    let _ = std::fs::remove_file(&out);
    let report: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
    let mut found: Vec<(String, u64)> = report["findings"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|finding| Some((finding["rule"].as_str()?.to_string(), finding["line"].as_u64()?)))
        .filter(|(_, line)| wanted.contains(line))
        .collect();
    found.sort();
    found
}

/// `==` against `Boolean.TRUE`, between two values that can only be cached boxes, as the fast path before `equals` or
/// `compareTo` of the same pair, and in the branch taken when one of two locals is null is not reported. Two `Boolean`
/// variables, ids read from objects, a large or reassigned value, a map value, a `reduce` accumulator, `new Boolean`,
/// a fast path before another pair, a local reassigned in the null branch, fields, a non-null pair, the branch of
/// `a != null || b != null`, an ordering such as `a.compareTo(b) < 0 || a == b` and `a == b && a.equals(b)` still are.
#[test]
fn boxed_primitive_equality_skips_canonical_and_cached_boxes_and_fast_paths() {
    assert_eq!(lines("BoxedPrimitiveEquality", "boxed", &[]), [13, 14, 15, 27, 33, 37, 41, 53, 63, 71, 73, 77, 84, 89, 90, 93]);
}

/// The `Boolean.TRUE` and cached-box lines come back under no other rule: the SpotBugs port skips them too in its
/// default hardened mode and reports them only with `--spotbugs-exact`. A comparison of two large boxes is reported
/// by the same rules in both modes.
#[test]
fn value_safe_boxes_are_skipped_by_every_rule() {
    let row = |rule: &str, line: u64| (rule.to_string(), line);
    let safe = [11, 12, 20, 36];
    assert_eq!(rules_on("boxed", &safe, false), []);
    let exact = [row("RC_REF_COMPARISON", 20), row("RC_REF_COMPARISON", 36), row("RC_REF_COMPARISON_BAD_PRACTICE_BOOLEAN", 11), row("RC_REF_COMPARISON_BAD_PRACTICE_BOOLEAN", 12)];
    assert_eq!(rules_on("boxed", &safe, true), exact);
    let large = [row("BoxedPrimitiveEquality", 33), row("RC_REF_COMPARISON", 33), row("ReferenceEquality", 33)];
    assert_eq!(rules_on("boxed", &[33], false), large);
    assert_eq!(rules_on("boxed", &[33], true), large);
}

/// `==` on a type that compares by value is not reported when `this` meets each element of a scan, when the same
/// expression also compares the pair with `equals` or `compareTo`, or in the branch taken when one of the pair is null.
/// `this` against a field, a call or a reassigned loop variable, strings, a field against another object, a fast path
/// before another pair, a pair known to be non-null, the branch of `a != null || b != null` and an ordering OR'ed with
/// `==` still are.
#[test]
fn reference_equality_skips_self_exclusion_fast_paths_and_null_branches() {
    assert_eq!(lines("ReferenceEquality", "identity", &[]), [15, 16, 17, 19, 20, 25, 36, 41, 42]);
}

/// `assertThat(a.equals(b)).isFalse()`, also after `as(...)`, checks on purpose that `equals` rejects a foreign type;
/// the same call asserted true, kept in a variable, and `Integer.equals(Long)` still are reported.
#[test]
fn equals_incompatible_type_skips_equals_asserted_false() {
    assert_eq!(lines("EqualsIncompatibleType", "asserted-false", &["--test-only"]), [14, 15, 18]);
}

/// A default-zone timestamp handed to an object in a test stays reported, as in main sources: the object may compare
/// it with an explicit zone (an expiry check), the test may read it back as epoch seconds or a day string, and a fluent
/// call of the test's own classes or of AssertJ may be an assertion. Only an explicit zone silences it.
#[test]
fn java_time_default_time_zone_reports_timestamps_tests_hand_to_objects() {
    let reported = [33, 38, 43, 48, 53, 57];
    assert_eq!(lines("JavaTimeDefaultTimeZone", "test-timestamps", &["--test-only"]), reported);
    assert_eq!(lines("JavaTimeDefaultTimeZone", "test-timestamps", &[]), reported);
}
