//! What `WeakAssertionInTest` says about a not-null or non-empty check whose value the same test pins later. A line
//! that ends in `// weak` is reported, every other line is silent.
use std::path::{Path, PathBuf};
use std::process::Command;

const RULE: &str = "WeakAssertionInTest";

fn tests() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests")
}

/// The reported and the marked lines of one fixture file.
fn judged(file: &str) -> (Vec<u64>, Vec<u64>) {
    let folder = tests().join("fixtures").join("weak-guards");
    let out = std::env::temp_dir().join(format!(
        "nitpicker-weak-guards-{}-{}.json",
        std::process::id(),
        file.replace('/', "-")
    ));
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["--format", "legacy"])
        .arg(&folder)
        .arg(
            tests()
                .join("fixtures")
                .join("own-rule-fp")
                .join("weak-assertions")
                .join("org"),
        )
        .args(["--rules", "_XPath", "--xpath-only", RULE, "--xpath-rules"])
        .arg(tests().join("rules").join("all.json"))
        .arg("--out")
        .arg(&out)
        .status()
        .expect("engine runs");
    assert!(status.success());
    let report = std::fs::read_to_string(&out).expect("report");
    let _ = std::fs::remove_file(&out);
    let report: serde_json::Value = serde_json::from_str(&report).expect("json");
    let findings = report["findings"].as_array().expect("findings");
    let mut found: Vec<u64> = findings
        .iter()
        .filter(|finding| Path::new(finding["file"].as_str().expect("file")).ends_with(file))
        .map(|finding| finding["line"].as_u64().expect("line"))
        .collect();
    found.sort_unstable();
    let text = std::fs::read_to_string(folder.join("p").join(file)).expect("fixture");
    let marked = text
        .lines()
        .enumerate()
        .filter(|(_, line)| line.ends_with("// weak"));
    (found, marked.map(|(index, _)| index as u64 + 1).collect())
}

fn check(file: &str) {
    let (found, marked) = judged(file);
    assert_eq!(found, marked, "{file}: reported lines, then marked lines");
}

/// `assertNotNull(map.get(k))` before `assertEquals(2, map.get(k).size())` only gives a clearer failure.
#[test]
fn a_read_that_is_pinned_when_read_again_is_silent() {
    check("ReadTwiceThenPinned.java");
}

/// A helper counts when it pins its parameter, or when it is out of sight and named as a check.
#[test]
fn a_value_handed_to_a_check_is_silent() {
    check("HandedToACheck.java");
}

/// Calls that act or take, another key or receiver, and later checks that prove nothing do not excuse the weak one.
#[test]
fn a_read_that_nothing_pins_is_reported() {
    check("StillWeak.java");
}

/// A helper may pin a copy of its parameter. A class literal is an argument like any other, and an argument that
/// moved on, a loop over the value or a presence check by another name leave the guard weak.
#[test]
fn helpers_and_arguments_are_followed_no_further_than_they_prove() {
    check("HelpersAndArguments.java");
}

#[test]
fn a_call_counts_as_acting_by_the_verb_it_is_and_not_by_the_noun_it_starts_like() {
    check("review/Names.java");
}

#[test]
fn equal_arguments_and_receivers_are_one_read_however_they_are_spelled() {
    check("review/Arguments.java");
}

#[test]
fn a_later_check_counts_wherever_it_runs_after_the_guard() {
    check("review/Places.java");
}

#[test]
fn a_realistic_test_class_mixes_both() {
    check("OrderImportTest.java");
}
