//! Which files the engine's TypeScript lint leaves to ESLint as `!parse`: those typescript-estree refuses, listed by
//! `parity/typescript-parse-expected.mts` over the same cases, and the few `stricter.txt` holds, which it parses but
//! where oxc reports an error of its own: names declared twice, which the type checker rejects, and invalid syntax.
//! Old octal numbers and escapes in a JavaScript script are the one thing read here that typescript-estree refuses.
mod lint_rows;
use std::path::{Path, PathBuf};
use std::process::Command;

type Row = Vec<serde_json::Value>;

fn lint(directory: &Path, files: &[(String, String)], rules: &str) -> Vec<Row> {
    std::fs::create_dir_all(directory).expect("directory");
    let lines: Vec<String> = files
        .iter()
        .map(|(name, text)| {
            std::fs::write(directory.join(name), text).expect("file");
            format!("{}\t{name}", directory.join(name).display())
        })
        .collect();
    let list = directory.join("list.tsv");
    std::fs::write(&list, lines.join("\n")).expect("list");
    let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["typescript-lint", "--rules", rules, "--files"])
        .arg(&list)
        .output()
        .expect("engine runs");
    let _ = std::fs::remove_dir_all(directory);
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    lint_rows::rows(&output.stdout)
}

fn scratch(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("nitpicker-engine-{name}-{}", std::process::id()))
}

fn cases(name: &str) -> Vec<(String, String)> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("typescript-parse")
        .join(name);
    let written = std::fs::read_to_string(path).expect("cases");
    // A case starts at a line `=== <name>`; an `===` inside a case's text does not start one.
    format!("\n{written}")
        .split("\n=== ")
        .skip(1)
        .map(|case| {
            let (name, text) = case.split_once('\n').expect("case name");
            (name.to_string(), text.to_string())
        })
        .collect()
}

fn unparsed(name: &str) -> Vec<String> {
    let files = cases(name);
    let found = lint(&scratch(name.trim_end_matches(".txt")), &files, "no-weak-hash");
    files
        .into_iter()
        .map(|(name, _)| name)
        .filter(|name| found.iter().any(|row| row[0] == name.as_str() && row[1] == "!parse"))
        .collect()
}

#[test]
fn files_are_unparsed_exactly_when_typescript_estree_refuses_them() {
    let expected = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("expected")
        .join("typescript-parse.json");
    let expected: Vec<String> =
        serde_json::from_str(&std::fs::read_to_string(expected).expect("expected")).expect("json");
    assert_eq!(unparsed("cases.txt"), expected);
}

#[test]
fn files_with_errors_only_oxc_reports_stay_unparsed() {
    let names: Vec<String> = cases("stricter.txt").into_iter().map(|(name, _)| name).collect();
    assert_eq!(unparsed("stricter.txt"), names);
}

#[test]
fn old_octals_are_read_in_scripts_and_refused_in_typescript() {
    let body = "exports.mode = 0644;\nexports.eight = 08;\nexports.text = \"\\08\";\n";
    let names = ["old.js", "old.cjs", "old.ts"];
    let files: Vec<(String, String)> = names.iter().map(|name| (name.to_string(), body.to_string())).collect();
    let rows = lint(&scratch("old-octals"), &files, "no-weak-hash");
    let refused: Vec<&Row> = rows.iter().filter(|row| row[1] == "!parse").collect();
    assert_eq!(refused.len(), 1, "{refused:?}");
    assert_eq!(refused[0][0], "old.ts");
}

#[test]
fn every_unparsed_row_says_why() {
    let files = vec![("with.js".to_string(), "\"use strict\"; with (a) {}\n".to_string())];
    let rows = lint(&scratch("reason"), &files, "no-weak-hash");
    let unparsed: Vec<&Row> = rows.iter().filter(|row| row[1] == "!parse").collect();
    assert_eq!(unparsed.len(), 1);
    assert!(
        unparsed
            .iter()
            .all(|row| row[4].as_str().is_some_and(|message| !message.is_empty())),
        "{unparsed:?}"
    );
}

#[test]
fn a_hashbang_after_a_byte_order_mark_is_read_as_one() {
    let body = "#!/usr/bin/env node\nexport const hash = createHash('md5');\n";
    let files = vec![
        ("marked.ts".to_string(), format!("\u{feff}{body}")),
        ("plain.ts".to_string(), body.to_string()),
    ];
    let rows = lint(&scratch("marked-hashbang"), &files, "no-weak-hash,no-comments");
    let of = |name: &str| {
        rows.iter()
            .filter(|row| row[0] == name)
            .map(|row| row[1..].to_vec())
            .collect::<Vec<Row>>()
    };
    assert_eq!(of("marked.ts"), of("plain.ts"));
    assert_eq!(of("marked.ts").len(), 1, "{rows:?}");
}

#[test]
fn a_script_with_a_byte_order_mark_is_still_a_script() {
    let body = "#!/usr/bin/env node\nimport { readFileSync } from \"node:fs\";\nexport async function main() { return readFileSync(\"a\"); }\n";
    let files = vec![
        ("marked.ts".to_string(), format!("\u{feff}{body}")),
        ("plain.ts".to_string(), body.to_string()),
    ];
    let rows = lint(
        &scratch("marked-script"),
        &files,
        "no-sync-node-api-in-async,test-must-use-production-runtime",
    );
    let of = |name: &str| {
        rows.iter()
            .filter(|row| row[0] == name)
            .map(|row| row[1..].to_vec())
            .collect::<Vec<Row>>()
    };
    assert_eq!(of("marked.ts"), of("plain.ts"));
    assert!(
        rows.iter()
            .all(|row| row[1] == "nitpicker/test-must-use-production-runtime"),
        "{rows:?}"
    );
}
