//! The matcher against what Node's `RegExp.prototype.test` answers for generated patterns, flags and inputs.
use super::JsRegex;
use std::path::PathBuf;

#[derive(serde::Deserialize)]
struct Cases {
    inputs: Vec<Vec<u16>>,
    cases: Vec<(String, String, String)>,
}

#[test]
fn matches_what_node_matches() {
    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("js-regex")
        .join("cases.json");
    let path = std::env::var("JS_REGEX_CASES").map_or(fixture, PathBuf::from);
    let cases: Cases = serde_json::from_str(&std::fs::read_to_string(path).expect("cases")).expect("json");
    let mut wrong = Vec::new();
    let mut uncovered = 0;
    for (pattern, flags, expected) in &cases.cases {
        let Some(regex) = JsRegex::new(pattern, flags) else {
            uncovered += 1;
            continue;
        };
        for (input, want) in cases.inputs.iter().zip(expected.chars().map(|bit| bit == '1')) {
            if regex.test(input) != Some(want) {
                wrong.push(format!(
                    "/{pattern}/{flags} on {:?}: node {want}",
                    String::from_utf16_lossy(input)
                ));
            }
        }
    }
    eprintln!("{} cases, {uncovered} uncovered", cases.cases.len());
    assert!(
        wrong.is_empty(),
        "{} wrong, {uncovered} uncovered:\n{}",
        wrong.len(),
        wrong[..wrong.len().min(
            std::env::var("JS_REGEX_SHOW")
                .ok()
                .and_then(|n| n.parse().ok())
                .unwrap_or(40)
        )]
            .join("\n")
    );
    assert!(uncovered * 50 <= cases.cases.len(), "{uncovered} uncovered");
}

#[test]
fn flags_new_regexp_rejects_make_the_literal_invalid() {
    assert!(super::is_valid("a", "dgimsuy") && super::is_valid("a", "v"));
    for flags in ["gg", "uv", "x", "G"] {
        assert!(!super::is_valid("a", flags), "{flags}");
    }
}

#[test]
fn exec_gives_the_groups_that_took_part() {
    let exec = |pattern: &str, text: &str| {
        let found = JsRegex::new(pattern, "")
            .expect("a pattern")
            .exec(text)
            .expect("an answer");
        found.unwrap_or_default().join("|")
    };
    assert_eq!(
        exec("^languages/([^/]+)/", "languages/java/a.mts"),
        "languages/java/|java"
    );
    assert_eq!(exec("(a)|(b)c", "xbc"), "bc|b");
    assert_eq!(exec("(?:(a)|b)*", "ab"), "ab");
    assert_eq!(exec("z", "a"), "");
}
