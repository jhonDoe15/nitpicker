//! `check-rules` reads the rule files of `tests/fixtures/custom-rules/`: every file in `valid/` loads, and every file in `broken/`
//! gives the problems listed in `expected.txt`, one per line as `file:line:column: message`. `unparsable/` holds
//! files that are not YAML at all, under another extension so tools that read every `.yaml` file can.
mod lint_rows;
use std::process::{Command, Output};

fn check(paths: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg("check-rules")
        .args(paths)
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .expect("engine")
}

#[test]
fn valid_rules_load() {
    let output = check(&["tests/fixtures/custom-rules/valid"]);
    assert_eq!(String::from_utf8_lossy(&output.stdout), "");
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        "4 rules in 4 files, no problems\n"
    );
}

#[test]
fn broken_rules_name_file_line_and_key() {
    let output = check(&["tests/fixtures/custom-rules/broken"]);
    let expected = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/custom-rules/expected.txt"
    ))
    .expect("expected");
    assert_eq!(String::from_utf8_lossy(&output.stdout), expected);
    assert_eq!(output.status.code(), Some(2));
}

#[test]
fn unparsable_yaml_names_file_line_and_column() {
    let folder = std::env::temp_dir().join(format!("custom-rules-unparsable-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("folder");
    let fixture = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/custom-rules/unparsable/bad-yaml.yaml.txt"
    );
    let file = folder.join("bad-yaml.yaml");
    std::fs::copy(fixture, &file).expect("copy");
    let output = check(&[file.to_str().expect("path")]);
    let _ = std::fs::remove_dir_all(&folder);
    let expected = format!("{}:3:10: invalid indentation in quoted scalar\n", file.display());
    assert_eq!(String::from_utf8_lossy(&output.stdout), expected);
    assert_eq!(output.status.code(), Some(2));
}

#[test]
fn missing_path_is_a_problem() {
    let output = check(&["tests/fixtures/custom-rules/none"]);
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "tests/fixtures/custom-rules/none:1:1: no such file or folder\n"
    );
    assert_eq!(output.status.code(), Some(2));
}

static LINTS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

fn lint(rules: &str) -> Output {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/custom-rules/typescript");
    let mut sources: Vec<_> = walk(std::path::Path::new(root), &std::path::Path::new(root).join("src"));
    sources.sort();
    let list: String = sources.iter().map(|path| format!("{path}\t./{path}\n")).collect();
    let run = LINTS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let file = std::env::temp_dir().join(format!("custom-rules-{}-{run}.tsv", std::process::id()));
    std::fs::write(&file, list).expect("list");
    let ids: Vec<String> = std::fs::read_dir(format!("{root}/rules"))
        .expect("rules")
        .map(|entry| {
            let name = entry.expect("entry").file_name().to_string_lossy().replace(".yaml", "");
            format!("custom/{name}")
        })
        .collect();
    let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args([
            "typescript-lint",
            "--rules",
            &ids.join(","),
            "--custom-rules",
            rules,
            "--files",
        ])
        .arg(&file)
        .current_dir(root)
        .output()
        .expect("engine");
    let _ = std::fs::remove_file(file);
    output
}

fn walk(root: &std::path::Path, folder: &std::path::Path) -> Vec<String> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(folder).expect("folder") {
        let path = entry.expect("entry").path();
        if path.is_dir() {
            found.extend(walk(root, &path));
        } else {
            found.push(path.strip_prefix(root).expect("inside").display().to_string());
        }
    }
    found
}

#[test]
fn typescript_rules_report_what_their_matchers_match() {
    let output = lint("rules");
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let found: String = lint_rows::rows(&output.stdout)
        .into_iter()
        .map(|row| format!("{}\n", serde_json::Value::Array(row)))
        .collect();
    let expected = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/custom-rules/typescript/expected.jsonl"
    ))
    .expect("expected");
    assert_eq!(found, expected);
}

#[test]
fn broken_rule_files_stop_the_lint() {
    let output = lint("../broken");
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("unknown-kind.yaml:5:9: `CallExpresion` is no ESTree"));
}
