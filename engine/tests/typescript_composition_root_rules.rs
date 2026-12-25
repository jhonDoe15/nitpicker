//! Runs the composition-root rules (no-branch-in-composition-root, no-process-access-outside-composition-root,
//! no-managed-resource-construction-outside-composition-roots) on fixtures
//! laid out under `src/main.ts`, `main/composition-root/`, `feature/` and `resources/`, and compares the findings with what the ESLint-plugin
//! rules reported for the same files. The expected file comes from
//! `parity/typescript-lint-expected.mts <list> <out> <the rules>`, with each file's path relative to the fixture directory.
mod lint_rows;
use std::path::{Path, PathBuf};
use std::process::Command;

type Row = Vec<serde_json::Value>;

const RULES: &str = "no-branch-in-composition-root,no-process-access-outside-composition-root,no-managed-resource-construction-outside-composition-roots";

fn sorted(mut rows: Vec<Row>) -> Vec<Row> {
    rows.sort_by_key(|row| serde_json::to_string(row).expect("text"));
    rows
}

fn listed(directory: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(directory).expect("fixtures") {
        let path = entry.expect("entry").path();
        if path.is_dir() {
            listed(&path, found);
        } else {
            found.push(path);
        }
    }
}

#[test]
fn composition_root_rules_report_what_the_eslint_rules_report() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let fixtures = root.join("fixtures").join("typescript-composition-roots");
    let mut files = Vec::new();
    listed(&fixtures, &mut files);
    files.sort();
    let lines: Vec<String> = files
        .iter()
        .map(|file| {
            let name = file
                .strip_prefix(&fixtures)
                .expect("inside")
                .to_string_lossy()
                .replace('\\', "/");
            let setup = name == "setupTests.ts";
            format!(
                "{}\t{name}\tno-process-access-outside-composition-root.test-setup={setup}",
                file.display()
            )
        })
        .collect();
    let list = std::env::temp_dir().join(format!("nitpicker-engine-composition-roots-{}.tsv", std::process::id()));
    std::fs::write(&list, lines.join("\n")).expect("list");
    let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["typescript-lint", "--rules", RULES, "--files"])
        .arg(&list)
        .output()
        .expect("engine runs");
    let _ = std::fs::remove_file(&list);
    assert!(output.status.success());
    let found = sorted(lint_rows::rows(&output.stdout));
    let expected: Vec<Row> = sorted(
        serde_json::from_str(
            &std::fs::read_to_string(root.join("expected").join("typescript-composition-roots.json")).expect("rows"),
        )
        .expect("json"),
    );
    assert!(!expected.is_empty());
    assert_eq!(found, expected);
}
