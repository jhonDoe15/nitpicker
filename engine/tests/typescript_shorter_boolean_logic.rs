//! Runs `shorter-boolean-logic` on a fixture project against a real TypeScript 7 compiler when one is installed, and
//! compares the findings and fixes with what the ESLint-plugin rule gave with the JavaScript compiler
//! (`NITPICKER_PARITY_FIXES=1 node engine/parity/typescript-typed-rule-expected.mts`).
mod lint_rows;
use std::path::{Path, PathBuf};
use std::process::Command;

type Row = Vec<serde_json::Value>;

fn compiler() -> Option<PathBuf> {
    if let Some(named) = std::env::var_os("NITPICKER_TYPESCRIPT_COMPILER") {
        return Some(PathBuf::from(named));
    }
    let platform = match (std::env::consts::OS, std::env::consts::ARCH) {
        ("linux", "x86_64") => "linux-x64",
        ("linux", "aarch64") => "linux-arm64",
        ("macos", "x86_64") => "darwin-x64",
        ("macos", "aarch64") => "darwin-arm64",
        ("windows", "x86_64") => "win32-x64",
        ("windows", "aarch64") => "win32-arm64",
        _ => return None,
    };
    let name = if cfg!(windows) { "tsc.exe" } else { "tsc" };
    let installed = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../node_modules/@typescript/typescript-{platform}/lib/{name}"));
    installed.is_file().then_some(installed)
}

fn lint(compiler: &Path) -> Vec<Row> {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/typescript-shorter-boolean-logic");
    let tag = std::process::id();
    let list = std::env::temp_dir().join(format!("nitpicker-engine-shorter-logic-{tag}.tsv"));
    let out = std::env::temp_dir().join(format!("nitpicker-engine-shorter-logic-{tag}.json"));
    let mut files: Vec<String> = std::fs::read_dir(fixture.join("src"))
        .expect("sources")
        .map(|entry| format!("src/{}", entry.expect("entry").file_name().to_string_lossy()))
        .collect();
    files.sort();
    let lines: Vec<String> = files
        .iter()
        .map(|file| format!("{}\t{file}", fixture.join(file).display()))
        .collect();
    std::fs::write(&list, lines.join("\n")).expect("list");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["typescript-lint", "--rules", "shorter-boolean-logic", "--files"])
        .arg(&list)
        .arg("--out")
        .arg(&out)
        .arg("--compiler")
        .arg(compiler)
        .arg("--project")
        .arg(fixture.join("tsconfig.json"))
        .status()
        .expect("engine runs");
    assert!(status.success());
    let rows = lint_rows::rows(std::fs::read_to_string(&out).expect("rows"));
    let _ = std::fs::remove_file(&list);
    let _ = std::fs::remove_file(&out);
    rows
}

fn sorted(mut rows: Vec<Row>) -> Vec<Row> {
    rows.sort_by_key(|row| serde_json::to_string(row).expect("text"));
    rows
}

#[test]
fn shorter_boolean_logic_matches_the_plugin_rule_with_its_fixes() {
    let Some(compiler) = compiler() else {
        eprintln!("no TypeScript 7 compiler installed; shorter-boolean-logic not compared");
        return;
    };
    let expected_file =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/expected/typescript-shorter-boolean-logic.json");
    let expected: Vec<Row> =
        serde_json::from_str(&std::fs::read_to_string(expected_file).expect("expected")).expect("json");
    let rows = lint(&compiler);
    assert!(rows.iter().any(|row| row.len() > 8), "some findings carry fixes");
    assert_eq!(sorted(rows), sorted(expected));
}
