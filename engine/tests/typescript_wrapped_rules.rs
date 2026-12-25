//! Runs the engine's ports of our wrapped upstream rules (no-magic-numbers, naming-convention) on fixtures and
//! compares the findings with what the ESLint-plugin rules reported for the same files with the same options. Each
//! expected file comes from `parity/typescript-lint-expected.mts <list> <out> <rule> "$(cat options-<set>.json)"`
//! run for each rule on its fixture, the rows of both rules together.
mod lint_rows;
use std::path::{Path, PathBuf};
use std::process::Command;

type Row = Vec<serde_json::Value>;

const RULES: [(&str, &str); 2] = [
    ("no-magic-numbers", "magic-numbers.ts"),
    ("naming-convention", "naming-convention.ts"),
];

fn sorted(mut rows: Vec<Row>) -> Vec<Row> {
    rows.sort_by_key(|row| serde_json::to_string(row).expect("text"));
    rows
}

fn tests() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests")
}

/// The rule's setting: `no-magic-numbers` takes its options object, `naming-convention` the options array.
fn setting(rule: &str, options: &serde_json::Value) -> String {
    let given = &options[rule];
    let value = if rule == "naming-convention" {
        given.clone()
    } else {
        given[0].clone()
    };
    format!("{rule}.options={value}")
}

fn engine_rows(set: &str) -> Vec<Row> {
    let fixtures = tests().join("fixtures").join("typescript-wrapped");
    let text = std::fs::read_to_string(fixtures.join(format!("options-{set}.json"))).expect("options");
    let options: serde_json::Value = serde_json::from_str(&text).expect("json");
    let mut rows = Vec::new();
    for (rule, file) in RULES {
        let list = std::env::temp_dir().join(format!(
            "nitpicker-engine-wrapped-{set}-{rule}-{}.tsv",
            std::process::id()
        ));
        std::fs::write(
            &list,
            format!("{}\t{file}\t{}", fixtures.join(file).display(), setting(rule, &options)),
        )
        .expect("list");
        let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
            .args(["typescript-lint", "--rules", rule, "--files"])
            .arg(&list)
            .output()
            .expect("engine runs");
        let _ = std::fs::remove_file(&list);
        assert!(output.status.success());
        rows.extend(lint_rows::rows(&output.stdout));
    }
    sorted(rows)
}

fn expected(set: &str) -> Vec<Row> {
    let file = tests().join("expected").join(format!("typescript-wrapped-{set}.json"));
    sorted(serde_json::from_str(&std::fs::read_to_string(file).expect("rows")).expect("json"))
}

#[test]
fn wrapped_rules_with_the_preset_options_match_eslint() {
    assert_eq!(engine_rows("preset"), expected("preset"));
}

#[test]
fn wrapped_rules_with_other_options_match_eslint() {
    assert_eq!(engine_rows("other"), expected("other"));
}
