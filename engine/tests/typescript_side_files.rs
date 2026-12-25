//! A rule that reads an imported file on the side reads it only when it parses cleanly, as the compiler would read
//! it; else the linted file goes back to the JavaScript rules, whose parser recovers. The expected rows are what the
//! ESLint rule reports (`parity/typescript-lint-expected.mts <list> <out> react-no-uncached-use-promise`).
mod lint_rows;
use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;

type Row = Vec<serde_json::Value>;

const READ: [&str; 2] = ["src/use-clean.tsx", "src/use-typed.tsx"];
const HANDED_BACK: [&str; 5] = [
    "src/use-annotation.tsx",
    "src/use-broken-value.tsx",
    "src/use-element.tsx",
    "src/use-same-line.tsx",
    "src/use-unterminated.tsx",
];

#[test]
fn a_helper_that_does_not_parse_hands_the_importing_file_back() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let project = root.join("fixtures").join("typescript-side-files");
    let lines: Vec<String> = READ
        .iter()
        .chain(&HANDED_BACK)
        .map(|name| format!("{}\t{name}", project.join(name).display()))
        .collect();
    let list = std::env::temp_dir().join(format!("nitpicker-engine-side-files-{}.tsv", std::process::id()));
    std::fs::write(&list, lines.join("\n")).expect("list");
    let arguments = ["typescript-lint", "--rules", "react-no-uncached-use-promise", "--files"];
    let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(arguments)
        .arg(&list)
        .output()
        .expect("engine runs");
    let _ = std::fs::remove_file(&list);
    assert!(output.status.success());
    let found: Vec<Row> = lint_rows::rows(&output.stdout);
    let expected: Vec<Row> = serde_json::from_str(
        &std::fs::read_to_string(root.join("expected").join("typescript-side-files.json")).expect("rows"),
    )
    .expect("json");
    let (handed, reported): (Vec<Row>, Vec<Row>) = found.into_iter().partition(|row| row[1] == "!parse");
    let handed: BTreeSet<&str> = handed.iter().filter_map(|row| row[0].as_str()).collect();
    assert_eq!(handed, BTreeSet::from(HANDED_BACK));
    let kept: Vec<Row> = expected
        .into_iter()
        .filter(|row| row[0].as_str().is_some_and(|file| !handed.contains(file)))
        .collect();
    let plain: Vec<Row> = reported.into_iter().map(|row| row[..7].to_vec()).collect();
    assert_eq!(plain, kept);
}

/// `no-copied-constant` reads its helpers by the same rule: a helper whose only errors are left to the checker and a
/// JavaScript helper holding TypeScript syntax are read, as the ESLint rule reads them (it reports both copies when
/// the helpers are production code); a helper that does not parse hands the test back. Integers from -10 to 10 are
/// counts and offsets, not copies.
#[test]
fn copied_constants_read_helpers_as_the_other_side_file_rules_do() {
    let project = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("typescript-side-files")
        .join("copied");
    let lines: Vec<String> = ["a.test.ts", "b.test.ts"]
        .iter()
        .map(|name| format!("{}\t{name}", project.join(name).display()))
        .collect();
    let list = std::env::temp_dir().join(format!("nitpicker-engine-side-files-copied-{}.tsv", std::process::id()));
    std::fs::write(&list, lines.join("\n")).expect("list");
    let arguments = ["typescript-lint", "--rules", "no-copied-constant", "--files"];
    let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(arguments)
        .arg(&list)
        .output()
        .expect("engine runs");
    let _ = std::fs::remove_file(&list);
    assert!(output.status.success());
    let found: Vec<Row> = lint_rows::rows(&output.stdout);
    let places: Vec<(String, String, u64, u64)> = found
        .iter()
        .map(|row| {
            (
                row[0].as_str().unwrap().to_string(),
                row[1].as_str().unwrap().to_string(),
                row[2].as_u64().unwrap(),
                row[3].as_u64().unwrap(),
            )
        })
        .collect();
    let copied = "nitpicker/no-copied-constant".to_string();
    let expected = vec![
        ("a.test.ts".to_string(), copied.clone(), 4, 20),
        ("a.test.ts".to_string(), copied.clone(), 5, 20),
        ("a.test.ts".to_string(), copied, 11, 20),
        ("b.test.ts".to_string(), "!parse".to_string(), 1, 1),
    ];
    assert_eq!(places, expected);
}
