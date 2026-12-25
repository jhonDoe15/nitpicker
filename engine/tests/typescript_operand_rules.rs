//! Runs the engine's operand rules (no-operand-slip, no-operand-depth-recursion) on fixtures and compares the
//! findings with what the ESLint-plugin rules reported for the same files. The expected file comes from
//! `parity/typescript-lint-expected.mts <list> <out> no-operand-slip,no-operand-depth-recursion`.
mod lint_rows;
use std::path::Path;
use std::process::Command;

type Row = Vec<serde_json::Value>;

const RULES: &str = "no-operand-slip,no-operand-depth-recursion";
const FILES: [&str; 2] = ["slips.ts", "recursion.ts"];

fn sorted(mut rows: Vec<Row>) -> Vec<Row> {
    rows.sort_by_key(|row| serde_json::to_string(row).expect("text"));
    rows
}

#[test]
fn operand_rules_report_what_the_eslint_rules_report() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("typescript-operands");
    let lines: Vec<String> = FILES
        .iter()
        .map(|name| format!("{}\t{name}", fixtures.join(name).display()))
        .collect();
    let list = std::env::temp_dir().join(format!("nitpicker-engine-operands-{}.tsv", std::process::id()));
    std::fs::write(&list, lines.join("\n")).expect("list");
    let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["typescript-lint", "--rules", RULES, "--files"])
        .arg(&list)
        .output()
        .expect("engine runs");
    let _ = std::fs::remove_file(&list);
    assert!(output.status.success());
    let found = sorted(lint_rows::rows(&output.stdout));
    let expected_file = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("expected")
        .join("typescript-operands.json");
    let expected: Vec<Row> =
        sorted(serde_json::from_str(&std::fs::read_to_string(expected_file).expect("rows")).expect("json"));
    assert_eq!(found, expected);
}

/// An alternating `&&`/`||` nest 1,500 levels deep (past what typescript-estree parses) used to cost minutes of
/// normalization; it must finish in bounded time and leave the process alive.
#[test]
fn extremely_deep_operator_nesting_is_skipped_in_bounded_time() {
    let mut nested = String::from("a0");
    for level in 1..1500 {
        nested = format!("(!(a{level}) {} {nested})", if level % 2 == 0 { "&&" } else { "||" });
    }
    let dir = std::env::temp_dir().join(format!("nitpicker-engine-deep-operands-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    let file = dir.join("deep.ts");
    std::fs::write(&file, format!("if (!({nested})) {{}}\n")).expect("source");
    let list = dir.join("list.tsv");
    std::fs::write(&list, format!("{}\tdeep.ts", file.display())).expect("list");
    let started = std::time::Instant::now();
    let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["typescript-lint", "--rules", RULES, "--files"])
        .arg(&list)
        .output()
        .expect("engine runs");
    let _ = std::fs::remove_dir_all(&dir);
    assert!(output.status.success());
    assert!(started.elapsed().as_secs() < 20, "took {:?}", started.elapsed());
    assert_eq!(lint_rows::rows(&output.stdout), Vec::<Row>::new());
}
