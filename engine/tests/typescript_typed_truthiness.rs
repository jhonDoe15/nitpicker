//! Runs `strict-boolean-expressions` on a fixture project against a real TypeScript 7 compiler when one is installed,
//! with the preset's options, and compares with what the ESLint-plugin rule reported with the JavaScript compiler
//! (`node engine/parity/typescript-typed-rule-expected.mts`). The `loose` project has no `strictNullChecks`.
mod lint_rows;
use std::path::{Path, PathBuf};
use std::process::Command;

type Row = Vec<serde_json::Value>;

const OPTIONS: &str = concat!(
    r#"{"allowAny":true,"allowNullableBoolean":true,"allowNullableEnum":false,"allowNullableNumber":false,"#,
    r#""allowNullableObject":true,"allowNullableString":true,"allowNumber":false,"allowString":true}"#
);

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

fn lint(compiler: &Path, (name, project): (&str, &str), files: &[&str], options: Option<&str>) -> Vec<Row> {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/typescript-typed-truthiness");
    let tag = format!("{name}-{}", std::process::id());
    let list = std::env::temp_dir().join(format!("nitpicker-engine-truthiness-{tag}.tsv"));
    let out = std::env::temp_dir().join(format!("nitpicker-engine-truthiness-{tag}.json"));
    let setting = options
        .map(|options| format!("\tstrict-boolean-expressions.options={options}"))
        .unwrap_or_default();
    let lines: Vec<String> = files
        .iter()
        .map(|file| format!("{}\t{file}{setting}", fixture.join(file).display()))
        .collect();
    std::fs::write(&list, lines.join("\n")).expect("list");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["typescript-lint", "--rules", "strict-boolean-expressions", "--files"])
        .arg(&list)
        .arg("--out")
        .arg(&out)
        .arg("--compiler")
        .arg(compiler)
        .arg("--project")
        .arg(fixture.join(project))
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
fn strict_boolean_expressions_matches_the_plugin_rule() {
    let Some(compiler) = compiler() else {
        eprintln!("no TypeScript 7 compiler installed; strict-boolean-expressions not compared");
        return;
    };
    let expected_file = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/expected/typescript-typed-truthiness.json");
    let expected: Vec<Row> =
        serde_json::from_str(&std::fs::read_to_string(expected_file).expect("expected")).expect("json");
    let mut rows = lint(
        &compiler,
        ("strict", "tsconfig.json"),
        &["src/conditions.ts", "src/calls.ts", "src/jsx.tsx"],
        Some(OPTIONS),
    );
    rows.extend(lint(
        &compiler,
        ("loose", "loose/tsconfig.json"),
        &["loose/loose.ts"],
        Some(OPTIONS),
    ));
    assert_eq!(sorted(rows), sorted(expected));
}

#[test]
fn default_options_let_numbers_through() {
    let Some(compiler) = compiler() else { return };
    let rows = lint(&compiler, ("defaults", "tsconfig.json"), &["src/conditions.ts"], None);
    let messages: Vec<&str> = rows.iter().map(|row| row[4].as_str().unwrap_or_default()).collect();
    assert!(!messages.is_empty());
    assert!(
        messages
            .iter()
            .all(|message| !message.starts_with("Unexpected number value")),
        "{messages:?}"
    );
}

#[test]
fn unreadable_options_leave_the_file_to_the_plugin() {
    let Some(compiler) = compiler() else { return };
    let rows = lint(
        &compiler,
        ("unreadable", "tsconfig.json"),
        &["src/conditions.ts"],
        Some("{not json"),
    );
    let rules: Vec<&str> = rows.iter().map(|row| row[1].as_str().unwrap_or_default()).collect();
    assert_eq!(rules, ["!types"]);
}

fn rendering(compiler: &Path, strings_allowed: bool) -> Vec<Row> {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/typescript-typed-truthiness");
    let tag = format!("rendering-{strings_allowed}-{}", std::process::id());
    let list = std::env::temp_dir().join(format!("nitpicker-engine-truthiness-{tag}.tsv"));
    let out = std::env::temp_dir().join(format!("nitpicker-engine-truthiness-{tag}.json"));
    let file = fixture.join("src/rendering.tsx");
    let line = format!(
        "{}\tsrc/rendering.tsx\treact-x/no-leaked-conditional-rendering.strings-allowed={strings_allowed}",
        file.display()
    );
    std::fs::write(&list, line).expect("list");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args([
            "typescript-lint",
            "--rules",
            "react-x/no-leaked-conditional-rendering",
            "--files",
        ])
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
    sorted(rows)
}

#[test]
fn leaked_conditional_rendering_matches_the_react_rule() {
    let Some(compiler) = compiler() else { return };
    let expected_file = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/expected/typescript-typed-rendering.json");
    let expected: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(expected_file).expect("expected")).expect("json");
    let rows = |name: &str| sorted(serde_json::from_value(expected[name].clone()).expect("rows"));
    assert_eq!(rendering(&compiler, true), rows("strings-allowed"));
    assert_eq!(rendering(&compiler, false), rows("strings-render"));
}
