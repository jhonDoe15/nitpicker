//! The fixes the engine's rules offer, against the fix ESLint prints for their JavaScript rules on the same files:
//! `NITPICKER_PARITY_FIXES=1 node parity/typescript-lint-expected.mts <list> expected/typescript-fix-rules.json <RULES>`
//! from the repository root, with the list built from `fixtures/typescript-fix-rules`. The cells after the
//! conditions are the merged fix `[start, end, text]` and the suggestions, in ESLint's units. The typed rules run on
//! the project `fixtures/typescript-typed-fix-rules` against a TypeScript 7 compiler when one is installed:
//! `NITPICKER_PARITY_FIXES=1 node parity/typescript-typed-rule-expected.mts <tsconfig> <list> <out> <rule>` per rule.
mod lint_rows;
use std::path::{Path, PathBuf};
use std::process::Command;

type Row = Vec<serde_json::Value>;

const RULES: &str = "bounded-container-teardown,container-pause-requires-finally-unpause,fake-timers-require-restore,hermetic-git-in-tests,no-comments,no-disabled-tls-verification,no-orm-query-logging,no-raised-test-timeout,no-test-retry,no-unused-dom-environment,preserve-error-cause,require-http-timeout,require-test-process-timeout,structured-catch-logging,test-tsconfig-pins-lib-and-types";
const SETTINGS: &str = "no-comments.validation=zod\tno-raised-test-timeout.test-ceiling=10000\tno-raised-test-timeout.hook-ceiling=10000\trequire-test-process-timeout.timeout=10000";
const STUB_SETTINGS: &str = "fake-timers-require-restore.globals=true\tfake-timers-require-restore.envs=true";
/// The facts for the files of `no-unused-dom-environment`: a runnable test file of a project with no DOM default.
const DOM_SETTINGS: &str = "no-unused-dom-environment.runnable=true\tno-unused-dom-environment.runner=vitest\tno-unused-dom-environment.environment=\tno-unused-dom-environment.aliases=[]";
const TYPED_RULES: &str = "no-accumulator-concat,no-falsy-default,strict-boolean-expressions";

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
    let mut entries: Vec<_> = std::fs::read_dir(dir)
        .expect("fixtures")
        .map(|entry| entry.expect("entry").path())
        .collect();
    entries.sort();
    for path in entries {
        let name = format!("{prefix}{}", path.file_name().expect("name").to_string_lossy());
        if path.is_dir() {
            listed(&path, &format!("{name}/"), lines);
        } else {
            let dom = if name.starts_with("no-unused-dom-environment/") {
                format!("\t{DOM_SETTINGS}")
            } else {
                String::new()
            };
            lines.push(format!("{}\t{name}\t{SETTINGS}\t{STUB_SETTINGS}{dom}", path.display()));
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
    let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["typescript-lint", "--rules", RULES, "--files"])
        .arg(&list)
        .output()
        .expect("engine runs");
    let _ = std::fs::remove_file(&list);
    assert!(output.status.success());
    let found: Vec<Row> = lint_rows::rows(&output.stdout);
    let expected: Vec<Row> = serde_json::from_str(
        &std::fs::read_to_string(root.join("expected").join("typescript-fix-rules.json")).expect("expected"),
    )
    .expect("json");
    assert!(expected.iter().any(|row| row.len() > 8), "the fixtures offer fixes");
    assert_eq!(sorted(found), sorted(expected));
}

#[test]
fn typed_fixes_are_the_fixes_eslint_prints() {
    let Some(compiler) = compiler() else {
        eprintln!("no TypeScript 7 compiler installed; typed rule fixes not compared");
        return;
    };
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let project = root.join("fixtures").join("typescript-typed-fix-rules");
    let mut lines = Vec::new();
    listed(&project.join("src"), "", &mut lines);
    let list = std::env::temp_dir().join(format!("nitpicker-engine-typed-fix-rules-{}.tsv", std::process::id()));
    let out = std::env::temp_dir().join(format!("nitpicker-engine-typed-fix-rules-{}.json", std::process::id()));
    std::fs::write(&list, lines.join("\n")).expect("list");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["typescript-lint", "--rules", TYPED_RULES, "--files"])
        .arg(&list)
        .arg("--out")
        .arg(&out)
        .arg("--compiler")
        .arg(&compiler)
        .arg("--project")
        .arg(project.join("tsconfig.json"))
        .status()
        .expect("engine runs");
    assert!(status.success());
    let found: Vec<Row> = lint_rows::rows(std::fs::read_to_string(&out).expect("rows"));
    let _ = std::fs::remove_file(&list);
    let _ = std::fs::remove_file(&out);
    let expected: Vec<Row> = serde_json::from_str(
        &std::fs::read_to_string(root.join("expected").join("typescript-typed-fix-rules.json")).expect("expected"),
    )
    .expect("json");
    assert!(expected.iter().any(|row| row.len() > 8), "the fixtures offer fixes");
    assert_eq!(sorted(found), sorted(expected));
}
