//! The fixes the engine's rules offer, against the fix ESLint prints for their JavaScript rules on the same files:
//! `NITPICKER_PARITY_FIXES=1 node parity/typescript-lint-expected.mts <list> expected/typescript-fix-rules.json <RULES>`
//! from the repository root, with the list built from `fixtures/typescript-fix-rules`. The cells after the
//! conditions are the merged fix `[start, end, text]` and the suggestions, in ESLint's units.
use std::path::Path;
use std::process::Command;

type Row = Vec<serde_json::Value>;

const RULES: &str = "bounded-container-teardown,container-pause-requires-finally-unpause,no-comments,no-disabled-tls-verification,preserve-error-cause,require-http-timeout,structured-catch-logging";
const SETTINGS: &str = "no-comments.validation=zod";

fn trimmed(mut row: Row) -> Row {
    while row.last().is_some_and(serde_json::Value::is_null) {
        row.pop();
    }
    row
}

fn sorted(rows: Vec<Row>) -> Vec<Row> {
    let mut rows: Vec<Row> = rows.into_iter().map(trimmed).collect();
    rows.sort_by_key(|row| serde_json::to_string(row).expect("text"));
    rows
}

fn listed(dir: &Path, prefix: &str, lines: &mut Vec<String>) {
    let mut entries: Vec<_> = std::fs::read_dir(dir).expect("fixtures").map(|entry| entry.expect("entry").path()).collect();
    entries.sort();
    for path in entries {
        let name = format!("{prefix}{}", path.file_name().expect("name").to_string_lossy());
        if path.is_dir() {
            listed(&path, &format!("{name}/"), lines);
        } else {
            lines.push(format!("{}\t{name}\t{SETTINGS}", path.display()));
        }
    }
}

#[test]
fn fixes_are_the_fixes_eslint_prints() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let mut lines = Vec::new();
    listed(&root.join("fixtures").join("typescript-fix-rules"), "", &mut lines);
    let list = std::env::temp_dir().join(format!("nitpicker-engine-fix-rules-{}.tsv", std::process::id()));
    std::fs::write(&list, lines.join("\n")).expect("list");
    let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine")).args(["typescript-lint", "--rules", RULES, "--files"]).arg(&list).output().expect("engine runs");
    let _ = std::fs::remove_file(&list);
    assert!(output.status.success());
    let found: Vec<Row> = serde_json::from_slice(&output.stdout).expect("json");
    let expected: Vec<Row> = serde_json::from_str(&std::fs::read_to_string(root.join("expected").join("typescript-fix-rules.json")).expect("expected")).expect("json");
    assert!(expected.iter().any(|row| row.len() > 8), "the fixtures offer fixes");
    assert_eq!(sorted(found), sorted(expected));
}
