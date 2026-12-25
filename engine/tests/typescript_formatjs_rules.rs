//! The eslint-plugin-formatjs rules the engine ports against what the preset's wrapped rules report, with the options
//! and `settings.formatjs` the preset gives them: every rule on `typescript-formatjs`. The expected rows come from
//! `parity/typescript-formatjs-expected.mts tests/fixtures/typescript-formatjs <out>`.
mod lint_rows;
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Numbers the file lists of one test process: the tests run in parallel threads and each writes its own list.
static LISTS: AtomicUsize = AtomicUsize::new(0);

type Row = Vec<serde_json::Value>;

const LITERAL: &str = r#"["literal"]"#;

const OPTIONS: [(&str, &str); 13] = [
    ("formatjs/enforce-default-message", LITERAL),
    ("formatjs/enforce-description", LITERAL),
    ("formatjs/enforce-placeholders", "[]"),
    ("formatjs/no-complex-selectors", "[]"),
    ("formatjs/no-invalid-icu", "[]"),
    ("formatjs/no-literal-string-in-jsx", "[]"),
    ("formatjs/no-missing-icu-plural-one-placeholders", "[]"),
    ("formatjs/no-multiple-plurals", "[]"),
    ("formatjs/no-multiple-whitespaces", "[]"),
    ("formatjs/no-offset", "[]"),
    ("formatjs/no-useless-message", "[]"),
    ("formatjs/prefer-full-sentence", "[]"),
    ("formatjs/prefer-pound-in-plural", "[]"),
];

/// The preset's `i18n.functionNames`, which the plugin reads as `additionalFunctionNames`.
const FUNCTION_NAMES: &str = r#"formatjs.additionalFunctionNames=["t"]"#;

fn sorted(mut rows: Vec<Row>) -> Vec<Row> {
    rows.sort_by_key(|row| serde_json::to_string(row).expect("text"));
    rows
}

fn fixtures() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("typescript-formatjs")
}

fn engine_rows(rules: &[&str], settings: &[String]) -> Vec<Row> {
    let fixtures = fixtures();
    let mut names: Vec<String> = std::fs::read_dir(&fixtures)
        .expect("fixtures")
        .map(|entry| entry.expect("entry").file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    let lines: Vec<String> = names
        .iter()
        .map(|name| format!("{}\t{name}\t{}", fixtures.join(name).display(), settings.join("\t")))
        .collect();
    let list = std::env::temp_dir().join(format!(
        "nitpicker-engine-formatjs-{}-{}.tsv",
        std::process::id(),
        LISTS.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::write(&list, lines.join("\n")).expect("list");
    let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["typescript-lint", "--rules", &rules.join(","), "--files"])
        .arg(&list)
        .output()
        .expect("engine runs");
    let _ = std::fs::remove_file(&list);
    assert!(output.status.success());
    lint_rows::rows(&output.stdout)
}

fn all_settings() -> Vec<String> {
    let mut settings: Vec<String> = OPTIONS
        .iter()
        .map(|(rule, given)| format!("{rule}.options={given}"))
        .collect();
    settings.push(FUNCTION_NAMES.to_string());
    settings
}

#[test]
fn formatjs_rules_report_what_the_preset_rules_report() {
    let rules: Vec<&str> = OPTIONS.iter().map(|(rule, _)| *rule).collect();
    let found = engine_rows(&rules, &all_settings());
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("expected")
        .join("typescript-formatjs.json");
    let expected: Vec<Row> = serde_json::from_str(&std::fs::read_to_string(path).expect("expected")).expect("json");
    // Counted before `expected` moves into `sorted`: the set borrows its rule names from it.
    let reporting = expected
        .iter()
        .filter_map(|row| row[1].as_str())
        .filter(|rule| rule.starts_with("formatjs/"))
        .collect::<std::collections::BTreeSet<&str>>()
        .len();
    assert_eq!(sorted(found), sorted(expected));
    assert_eq!(reporting, OPTIONS.len(), "every rule reports in the fixtures");
}

#[test]
fn a_file_without_a_rules_options_does_not_run_it() {
    let rules: Vec<&str> = OPTIONS.iter().map(|(rule, _)| *rule).collect();
    let (offset, given) = OPTIONS[9];
    let found = engine_rows(&rules, &[format!("{offset}.options={given}")]);
    assert!(!found.is_empty());
    // A file the rule hands back to JavaScript has a `_HandBack` row, whose message names the rules it goes back for.
    assert!(
        found
            .iter()
            .all(|row| row[1] == offset || (row[1] == "_HandBack" && row[4] == offset))
    );
    assert!(found.iter().any(|row| row[1] == offset));
}

/// Without the preset's name list, `t(...)` is no message call, and the doubled space in its message goes unreported.
#[test]
fn an_additional_function_name_comes_from_the_settings() {
    let rule = "formatjs/no-multiple-whitespaces";
    let options = format!("{rule}.options=[]");
    let named = engine_rows(&[rule], &[options.clone(), FUNCTION_NAMES.to_string()]);
    let unnamed = engine_rows(&[rule], &[options]);
    assert_eq!(named.len(), unnamed.len() + 1);
}
