//! `no-unindexed-foreign-key` on the engine against what its ESLint-plugin rule reports. The rule reads every
//! package.json above a file and looks for migrations under the top one, so each fixture project is copied to a
//! temporary folder first, out of this repository. The expected rows come from
//! `parity/typescript-lint-expected.mts <list> <out> no-unindexed-foreign-key` over a copy of the fixtures, with each
//! file reported by its path in the fixtures folder.
mod lint_rows;
use std::path::{Path, PathBuf};
use std::process::Command;

type Row = Vec<serde_json::Value>;

const RULE: &str = "no-unindexed-foreign-key";

fn sorted(mut rows: Vec<Row>) -> Vec<Row> {
    rows.sort_by_key(|row| serde_json::to_string(row).expect("text"));
    rows
}

fn copy_tree(from: &Path, to: &Path, files: &mut Vec<PathBuf>) {
    std::fs::create_dir_all(to).expect("folder");
    for entry in std::fs::read_dir(from).expect("fixtures") {
        let entry = entry.expect("entry");
        let target = to.join(entry.file_name());
        if entry.file_type().expect("type").is_dir() {
            copy_tree(&entry.path(), &target, files);
        } else {
            std::fs::copy(entry.path(), &target).expect("copy");
            files.push(target);
        }
    }
}

#[test]
fn foreign_key_rule_reports_what_the_eslint_rule_reports() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let copy = std::env::temp_dir().join(format!("nitpicker-engine-foreign-keys-{}", std::process::id()));
    let mut files = Vec::new();
    copy_tree(
        &root.join("fixtures").join("typescript-foreign-keys"),
        &copy,
        &mut files,
    );
    let mut lines: Vec<String> = files
        .iter()
        .filter(|file| file.extension().is_some_and(|extension| extension == "ts"))
        .map(|file| {
            format!(
                "{}\t{}",
                file.display(),
                file.strip_prefix(&copy).expect("inside").display()
            )
        })
        .collect();
    lines.sort();
    let list = copy.join("list.tsv");
    std::fs::write(&list, lines.join("\n")).expect("list");
    let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["typescript-lint", "--rules", RULE, "--files"])
        .arg(&list)
        .output()
        .expect("engine runs");
    let _ = std::fs::remove_dir_all(&copy);
    assert!(output.status.success());
    let found: Vec<Row> = lint_rows::rows(&output.stdout);
    let expected: Vec<Row> = serde_json::from_str(
        &std::fs::read_to_string(root.join("expected").join("typescript-foreign-keys.json")).expect("expected"),
    )
    .expect("json");
    assert!(!expected.is_empty());
    assert_eq!(sorted(found), sorted(expected));
}
