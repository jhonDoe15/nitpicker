//! Error Prone checks hardened against the false positives of #4076, #4077, #4082 and #4065: each fixture pairs the
//! shapes no longer reported with the nearest real defects, which still are. These depart from Error Prone on purpose
//! (see the known differences in docs/java-preset/error-prone-and-nullaway.md).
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

/// `==` against `Boolean.TRUE`, between two values that can only be cached boxes, as the fast path before `equals` or
/// `compareTo` of the same pair, and in the branch taken when one of two locals is null is not reported. Two `Boolean`
/// variables, ids read from objects, a large or reassigned value, a map value, a `reduce` accumulator, `new Boolean`,
/// a fast path before another pair, a local reassigned in the null branch, fields, a non-null pair, the branch of
/// `a != null || b != null`, an ordering such as `a.compareTo(b) < 0 || a == b` and `a == b && a.equals(b)` still are.
#[test]
fn boxed_primitive_equality_skips_canonical_and_cached_boxes_and_fast_paths() {
    assert_eq!(lines("BoxedPrimitiveEquality", "boxed", &[]), [13, 14, 15, 27, 33, 37, 41, 53, 63, 71, 73, 77, 84, 89, 90, 93]);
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

/// On test sources a timestamp `now()` stored into a new object, a builder step or a setter of the test's own classes,
/// directly or through a local, is not reported. One handed to any other method (AssertJ's `isBefore`, `with`),
/// unused, asserted on, compared, read for its hour or date, mixed with an explicit zone, or stored where the test reads
/// a date or time back still is, and so is `LocalDate.now()`. Main sources report every one.
#[test]
fn java_time_default_time_zone_skips_stored_timestamps_in_tests() {
    let reported = [39, 40, 41, 42, 48, 49, 51, 52, 56, 60, 66, 67, 70, 72, 75, 81];
    assert_eq!(lines("JavaTimeDefaultTimeZone", "test-timestamps", &["--test-only"]), reported);
    assert_eq!(lines("JavaTimeDefaultTimeZone", "test-timestamps", &[]), [[30, 32, 34, 35].as_slice(), &reported].concat());
}
