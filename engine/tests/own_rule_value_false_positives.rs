use std::path::Path;
use std::process::Command;

fn reported_lines(rule: &str, file: &str) -> Vec<u64> {
    let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let out = std::env::temp_dir().join(format!(
        "nitpicker-value-fp-{rule}-{}.json",
        std::process::id()
    ));
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["--format", "legacy"])
        .arg(tests.join("fixtures/own-rule-fp/java-values"))
        .args(["--rules", "_XPath", "--out"])
        .arg(&out)
        .arg("--xpath-rules")
        .arg(tests.join("rules/all.json"))
        .arg("--xpath-only")
        .arg(rule)
        .status()
        .expect("engine runs");
    assert!(status.success());
    let text = std::fs::read_to_string(&out).expect("report");
    let report: serde_json::Value = serde_json::from_str(&text).expect("json");
    let _ = std::fs::remove_file(&out);
    let mut lines: Vec<u64> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .filter(|finding| finding["file"].as_str().expect("file").ends_with(file))
        .map(|finding| finding["line"].as_u64().expect("line"))
        .collect();
    lines.sort_unstable();
    lines
}

fn marked_lines(file: &str, marker: &str) -> Vec<u64> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/own-rule-fp/java-values/p")
        .join(file);
    let source = std::fs::read_to_string(path).expect("fixture");
    let lines: Vec<u64> = (1..)
        .zip(source.lines())
        .filter(|(_, line)| line.ends_with(marker))
        .map(|(number, _)| number)
        .collect();
    assert!(!lines.is_empty());
    lines
}

fn assert_reports_marked(rule: &str, file: &str, marker: &str) {
    assert_eq!(
        reported_lines(rule, file),
        marked_lines(file, marker),
        "{rule}"
    );
}

#[test]
fn enum_bounded_collections_are_not_unbounded() {
    assert_reports_marked("UnboundedCollectionField", "Registry.java", "// reported");
}

#[test]
fn a_stop_callback_has_no_failure_to_forward() {
    assert_reports_marked("FutureWithoutException", "Futures.java", "// reported");
}

#[test]
fn a_key_of_parts_that_cannot_hold_the_delimiter_is_collision_free() {
    assert_reports_marked("DelimitedLookupKey", "Keys.java", "// reported");
}

#[test]
fn a_configured_delimiter_is_a_hint_and_other_values_stay_reported() {
    assert_reports_marked("UnquotedRegexValue", "Delimiters.java", "// reported");
    assert_reports_marked("ConfiguredRegexDelimiter", "Delimiters.java", "// hint");
}

#[test]
fn a_filtered_or_mapped_presence_check_guards_the_optional() {
    assert_reports_marked("OptionalGet", "Guards.java", "// reported");
}

#[test]
fn a_rejected_input_answered_beside_a_logging_catch_needs_no_trace() {
    assert_reports_marked("CatchLogWithoutException", "Catches.java", "// reported");
}

#[test]
fn a_superclass_release_of_its_own_field_does_not_release_a_shadowing_one() {
    assert_reports_marked("TimerNotStoppedOnClose", "Timers.java", "// reported");
}

#[test]
fn a_value_named_as_a_whole_pattern_is_not_quoted() {
    assert_reports_marked("UnquotedRegexValue", "Patterns.java", "// reported");
}

#[test]
fn a_wait_on_an_http_client_with_a_default_timeout_is_bounded() {
    assert_reports_marked("UnboundedWait", "Waited.java", "// reported");
}

#[test]
fn a_key_lookup_or_an_ambiguity_check_needs_no_order() {
    assert_reports_marked("UnorderedQuery", "Pages.java", "// reported");
}

#[test]
fn a_self_call_that_runs_the_plain_overload_skips_no_proxy() {
    assert_reports_marked("SpringProxySelfCall", "Overloads.java", "// reported");
}

#[test]
fn clearing_a_property_that_had_no_value_is_part_of_the_restore() {
    assert_reports_marked("GlobalStateLeakInTest", "Restores.java", "// reported");
}

#[test]
fn one_part_of_coordinates_is_not_a_dropped_rest() {
    assert_reports_marked("PairSplitDropsRest", "Coordinates.java", "// reported");
}
