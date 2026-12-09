//! A rule that reads an imported file on the side reads it only when it parses cleanly, as the compiler would read
//! it; else the linted file goes back to the JavaScript rules, whose parser recovers. The expected rows are what the
//! ESLint rule reports (`parity/typescript-lint-expected.mts <list> <out> react-no-uncached-use-promise`).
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
    let lines: Vec<String> =
        READ.iter().chain(&HANDED_BACK).map(|name| format!("{}\t{name}", project.join(name).display())).collect();
    let list = std::env::temp_dir().join(format!("nitpicker-engine-side-files-{}.tsv", std::process::id()));
    std::fs::write(&list, lines.join("\n")).expect("list");
    let arguments = ["typescript-lint", "--format", "legacy", "--rules", "react-no-uncached-use-promise", "--files"];
    let output =
        Command::new(env!("CARGO_BIN_EXE_nitpicker-engine")).args(arguments).arg(&list).output().expect("engine runs");
    let _ = std::fs::remove_file(&list);
    assert!(output.status.success());
    let found: Vec<Row> = serde_json::from_slice(&output.stdout).expect("json");
    let expected: Vec<Row> = serde_json::from_str(
        &std::fs::read_to_string(root.join("expected").join("typescript-side-files.json")).expect("rows"),
    )
    .expect("json");
    let (handed, reported): (Vec<Row>, Vec<Row>) = found.into_iter().partition(|row| row[1] == "!parse");
    let handed: BTreeSet<&str> = handed.iter().filter_map(|row| row[0].as_str()).collect();
    assert_eq!(handed, BTreeSet::from(HANDED_BACK));
    let kept: Vec<Row> =
        expected.into_iter().filter(|row| row[0].as_str().is_some_and(|file| !handed.contains(file))).collect();
    let plain: Vec<Row> = reported.into_iter().map(|row| row[..7].to_vec()).collect();
    assert_eq!(plain, kept);
}
