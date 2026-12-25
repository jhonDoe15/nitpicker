//! Error Prone checks hardened against the false positives of #4076, #4077 and #4082: each fixture pairs the shapes no
//! longer reported with the nearest real defects, which still are. These depart from Error Prone on purpose (see the
//! known differences in docs/java-preset/error-prone-and-nullaway.md). The #4065 fixtures pair the stored test
//! timestamps no longer reported with what stays reported.
use std::path::Path;
use std::process::Command;

/// The sorted lines the engine reports for one check on a fixture folder under `fixtures/errorprone-fp`. A run that
/// fails or writes no report yields no lines, which no test expects.
fn lines(check: &str, fixture: &str, flags: &[&str]) -> Vec<u64> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("errorprone-fp")
        .join(fixture);
    let out = std::env::temp_dir().join(format!(
        "nitpicker-ep-value-fp-{}-{fixture}-{}.json",
        std::process::id(),
        flags.len()
    ));
    let ran = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(&root)
        .args(["--rules", "_ErrorProne", "--out"])
        .arg(&out)
        .args(["--errorprone-only", check])
        .args(flags)
        .status()
        .is_ok_and(|status| status.success());
    let text = if ran {
        std::fs::read_to_string(&out).unwrap_or_default()
    } else {
        String::new()
    };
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

/// The rule and line of every Error Prone, SpotBugs and PMD equality finding on `wanted` lines of a fixture, every check
/// running, so a test sees a line one rule stops reporting come back under another rule's name.
fn rules_on(fixture: &str, wanted: &[u64], exact: bool) -> Vec<(String, u64)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("errorprone-fp")
        .join(fixture);
    let out = std::env::temp_dir().join(format!(
        "nitpicker-ep-value-fp-{}-{fixture}-all-{exact}.json",
        std::process::id()
    ));
    let mode: &[&str] = if exact { &["--spotbugs-exact"] } else { &[] };
    let pmd = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("rules")
        .join("all.json");
    let ran = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(&root)
        .args(["--rules", "_ErrorProne,_SpotBugs,_XPath", "--out"])
        .arg(&out)
        .arg("--xpath-rules")
        .arg(&pmd)
        .args(mode)
        .status();
    let text = if ran.is_ok_and(|status| status.success()) {
        std::fs::read_to_string(&out).unwrap_or_default()
    } else {
        String::new()
    };
    let _ = std::fs::remove_file(&out);
    let report: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
    let mut found: Vec<(String, u64)> = report["findings"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|finding| Some((finding["rule"].as_str()?.to_string(), finding["line"].as_u64()?)))
        .filter(|(rule, line)| wanted.contains(line) && equality_rule(rule))
        .collect();
    found.sort();
    found
}

/// `==` against `Boolean.TRUE` of `Boolean.valueOf(..)` or of a local that starts as an autoboxed `boolean`, between
/// two values that can only be cached boxes, as the fast path before `equals` or `compareTo` of the same pair (alone or
/// behind a null test of the pair), and in the branch taken when one of two locals is null is not reported. A `Boolean`
/// parameter, field, deserialized value or `new Boolean` local against `Boolean.TRUE`, two `Boolean` variables, ids
/// read from objects, a large value, a value reassigned also through parentheses (`(x)++`, `(x) = v`), a map value, a
/// `reduce` accumulator, `new Boolean`, a fast path before another pair or behind another condition, a local
/// reassigned in the null branch, fields, a non-null pair, the branch of `a != null || b != null`, an ordering such as
/// `a.compareTo(b) < 0 || a == b` and `a == b && a.equals(b)` still are.
#[test]
fn boxed_primitive_equality_skips_canonical_and_cached_boxes_and_fast_paths() {
    assert_eq!(
        lines("BoxedPrimitiveEquality", "boxed", &[]),
        [
            11, 12, 13, 14, 15, 27, 33, 37, 41, 53, 63, 71, 73, 77, 84, 89, 90, 93, 102, 107, 109, 117, 122
        ]
    );
}

/// The checks the engine hands back to Error Prone for a fixture folder, every Error Prone check running.
fn handed_back(fixture: &str) -> Vec<String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("errorprone-fp")
        .join(fixture);
    let out = std::env::temp_dir().join(format!(
        "nitpicker-ep-value-fp-{}-{fixture}-handed.json",
        std::process::id()
    ));
    let ran = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(&root)
        .args(["--rules", "_ErrorProne", "--out"])
        .arg(&out)
        .status();
    let text = if ran.is_ok_and(|status| status.success()) {
        std::fs::read_to_string(&out).unwrap_or_default()
    } else {
        String::new()
    };
    let _ = std::fs::remove_file(&out);
    let report: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
    let mut rules: Vec<String> = report["handBacks"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|hand_back| hand_back["rules"].as_array().cloned().unwrap_or_default())
        .filter_map(|rule| rule.as_str().map(String::from))
        .collect();
    rules.sort();
    rules
}

/// A local declared in a case group of an old-style `switch` and reassigned in a later group is not taken as a cached
/// box: its comparison goes on to be reported (the engine cannot place nulls inside a switch, so it hands the file to
/// Error Prone, which reports it). The same local never reassigned is skipped, and nothing is handed back; the switch
/// itself is still reported by StatementSwitchToExpressionSwitch, so the engine ran on that file.
#[test]
fn boxed_local_reassigned_in_a_later_case_group_stays_reported() {
    assert_eq!(
        handed_back("boxed-switch"),
        ["BoxedPrimitiveEquality", "ReferenceEquality"]
    );
    assert_eq!(handed_back("boxed-switch-kept"), Vec::<String>::new());
    assert_eq!(
        lines("StatementSwitchToExpressionSwitch", "boxed-switch-kept", &[]),
        [6]
    );
}

/// Whether a rule reports `==` between objects: the Error Prone, PMD and SpotBugs rules the boxed fixtures pin.
fn equality_rule(rule: &str) -> bool {
    rule.ends_with("Equality")
        || rule == "CompareObjectsWithEquals"
        || rule.starts_with("RC_REF_COMPARISON")
        || rule.starts_with("ES_COMPARING")
}

/// The rows `rules_on` should find: each line paired with each rule.
fn rows(lines: &[u64], rules: &[&str]) -> Vec<(String, u64)> {
    let mut rows: Vec<(String, u64)> = lines
        .iter()
        .flat_map(|line| rules.iter().map(move |rule| (rule.to_string(), *line)))
        .collect();
    rows.sort();
    rows
}

/// The skipped box lines come back under no other Error Prone or SpotBugs rule: the SpotBugs port makes the same
/// decision in its default hardened mode and answers as SpotBugs only with `--spotbugs-exact`. PMD's
/// CompareObjectsWithEquals still reports the cached boxes, the fast path and the null branch (a known remainder); it
/// skips `Boolean.TRUE` by its all-caps name. A `Boolean` read back from a stream or made with `new Boolean`, two large
/// boxes, a fast path behind an unrelated condition and boxes reassigned through parentheses are reported by all three
/// rules in both modes, and by PMD; SpotBugs itself drops a comparison its method follows with `equals` (line 109).
#[test]
fn value_safe_boxes_are_skipped_by_every_rule() {
    let pmd = "CompareObjectsWithEquals";
    let skipped = [20, 36, 39, 40, 45, 91, 92, 95, 98];
    assert_eq!(
        rules_on("boxed", &skipped, false),
        rows(&[20, 36, 39, 40, 45, 91, 92], &[pmd])
    );
    let mut exact = rows(&[20, 36, 39, 40, 45, 91, 92], &[pmd]);
    exact.extend(rows(&[20, 36, 40, 92], &["RC_REF_COMPARISON"]));
    exact.extend(rows(&[95, 98], &["RC_REF_COMPARISON_BAD_PRACTICE_BOOLEAN"]));
    exact.sort();
    assert_eq!(rules_on("boxed", &skipped, true), exact);
    let made = rows(
        &[102, 107],
        &[
            "BoxedPrimitiveEquality",
            "RC_REF_COMPARISON_BAD_PRACTICE_BOOLEAN",
            "ReferenceEquality",
        ],
    );
    assert_eq!(rules_on("boxed", &[102, 107], false), made);
    assert_eq!(rules_on("boxed", &[102, 107], true), made);
    let mut boxes = rows(
        &[33, 109, 117, 122],
        &["BoxedPrimitiveEquality", pmd, "ReferenceEquality"],
    );
    boxes.extend(rows(&[33, 117, 122], &["RC_REF_COMPARISON"]));
    boxes.sort();
    assert_eq!(rules_on("boxed", &[33, 109, 117, 122], false), boxes);
    assert_eq!(rules_on("boxed", &[33, 109, 117, 122], true), boxes);
    let identity = [14, 18, 23, 24, 29, 43];
    assert_eq!(rules_on("identity", &identity, false), rows(&identity, &[pmd]));
    assert_eq!(rules_on("identity", &identity, true), rows(&identity, &[pmd]));
}

/// In a test, a `ZonedDateTime` or `OffsetDateTime` `now()` that is only stored in a Lombok builder property or a record
/// component is not reported. A class with logic, a derived value, a method that also names an offset, a local, a
/// property the file reads back, a `LocalDate` and the same shape in main code still are.
#[test]
fn java_time_default_time_zone_skips_timestamps_tests_only_store() {
    assert_eq!(
        lines("JavaTimeDefaultTimeZone", "test-payloads", &[]),
        [7, 7, 7, 21, 25, 29, 33]
    );
}

/// `==` on a type that compares by value is not reported when `this` meets each element of a scan, when the same
/// expression also compares the pair with `equals` or `compareTo`, or in the branch taken when one of the pair is null.
/// `this` against a field, a call or a reassigned loop variable, strings, a field against another object, a fast path
/// before another pair, a pair known to be non-null, the branch of `a != null || b != null` and an ordering OR'ed with
/// `==` still are.
#[test]
fn reference_equality_skips_self_exclusion_fast_paths_and_null_branches() {
    assert_eq!(
        lines("ReferenceEquality", "identity", &[]),
        [15, 16, 17, 19, 20, 25, 36, 41, 42]
    );
}

/// `assertThat(a.equals(b)).isFalse()`, also after `as(...)`, checks on purpose that `equals` rejects a foreign type;
/// the same call asserted true, kept in a variable, and `Integer.equals(Long)` still are reported.
#[test]
fn equals_incompatible_type_skips_equals_asserted_false() {
    assert_eq!(
        lines("EqualsIncompatibleType", "asserted-false", &["--test-only"]),
        [14, 15, 18]
    );
}

/// A default-zone timestamp handed to an object in a test stays reported, as in main sources: the object may compare
/// it with an explicit zone (an expiry check), the test may read it back as epoch seconds or a day string, and a fluent
/// call of the test's own classes or of AssertJ may be an assertion. Only an explicit zone silences it.
#[test]
fn java_time_default_time_zone_reports_timestamps_tests_hand_to_objects() {
    let reported = [33, 38, 43, 48, 53, 57];
    assert_eq!(
        lines("JavaTimeDefaultTimeZone", "test-timestamps", &["--test-only"]),
        reported
    );
    assert_eq!(lines("JavaTimeDefaultTimeZone", "test-timestamps", &[]), reported);
}
