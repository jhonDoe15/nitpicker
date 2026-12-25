//! eslint-plugin-functional's prefer-immutable-types with the options of the domain preset on the engine, against a
//! real TypeScript 7 compiler when one is installed. The expected rows, suggestions included, come from
//! `parity/typescript-typed-rule-expected.mts` with the preset's wrapped plugin rule and `NITPICKER_PARITY_FIXES=1`.
//! The plugin rule overflows the stack on `src/limits/expanding.ts`, and `src/known/` holds the cases of the known
//! differences in the engine's README: two files the engine hands back, and one whose plugin result depends on the
//! order of type ids, where the rows are the engine's.
mod lint_rows;
use std::path::{Path, PathBuf};
use std::process::Command;

type Row = Vec<serde_json::Value>;

const FILES: [&str; 16] = [
    "src/basics/parameters.ts",
    "src/basics/patterns.ts",
    "src/basics/returns.ts",
    "src/known/mixed-readonly.ts",
    "src/known/renamed-keys.ts",
    "src/known/sibling-order.ts",
    "src/limits/expanding.ts",
    "src/limits/nested.ts",
    "src/members/classes.ts",
    "src/members/functions.ts",
    "src/members/script.js",
    "src/members/symbols.ts",
    "src/types/conditional.ts",
    "src/types/lib.ts",
    "src/types/mapped.ts",
    "src/types/unions.ts",
];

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

fn sorted(mut rows: Vec<Row>) -> Vec<Row> {
    rows.sort_by_key(|row| serde_json::to_string(row).expect("text"));
    rows
}

fn lint(compiler: &Path, name: &str) -> Vec<Row> {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/typescript-typed-immutable");
    let list = std::env::temp_dir().join(format!(
        "nitpicker-engine-typed-immutable-{name}-{}.tsv",
        std::process::id()
    ));
    let out = std::env::temp_dir().join(format!(
        "nitpicker-engine-typed-immutable-{name}-{}.json",
        std::process::id()
    ));
    let lines: Vec<String> = FILES
        .iter()
        .map(|file| format!("{}\t{file}", fixture.join(file).display()))
        .collect();
    std::fs::write(&list, lines.join("\n")).expect("list");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args([
            "typescript-lint",
            "--rules",
            "functional/prefer-immutable-types",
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
fn prefer_immutable_types_matches_the_plugin_rule_on_the_fixture_project() {
    let Some(compiler) = compiler() else {
        eprintln!("no TypeScript 7 compiler installed; prefer-immutable-types not compared");
        return;
    };
    let text = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/expected/typescript-typed-immutable.json"),
    );
    let expected: Vec<Row> = serde_json::from_str(&text.expect("expected")).expect("json");
    assert_eq!(lint(&compiler, "compiler"), sorted(expected));
}

#[test]
fn every_file_stays_with_the_plugin_rule_without_the_compiler() {
    let missing = std::env::temp_dir().join("nitpicker-engine-no-such-compiler");
    let rows = lint(&missing, "missing");
    let rules: Vec<&str> = rows.iter().map(|row| row[1].as_str().unwrap_or_default()).collect();
    assert_eq!(rules, ["!types"; FILES.len()]);
}
