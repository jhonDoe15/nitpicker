//! `require-atomic-updates` on the engine against what its ESLint-plugin rule reports for the same files, once per
//! option set. Each expected file comes from `parity/typescript-lint-expected.mts <list> <out> require-atomic-updates
//! '{"require-atomic-updates":[{"allowProperties":<bool>}]}'` over every file of `fixtures/typescript-atomic-updates`;
//! the node-globals set also runs with `NITPICKER_PARITY_GLOBALS=node`.
mod lint_rows;
use std::path::Path;
use std::process::Command;

type Row = Vec<serde_json::Value>;

/// The `globals` package's node globals that the fixtures name; the others cannot change what the rule reports there.
const NODE_GLOBALS: &str = "Buffer,exports,module,process";

fn sorted(mut rows: Vec<Row>) -> Vec<Row> {
    rows.sort_by_key(|row| serde_json::to_string(row).expect("text"));
    rows
}

fn fixtures() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("typescript-atomic-updates")
}

fn engine_rows(settings: &str, name: &str) -> Vec<Row> {
    let mut names: Vec<String> = std::fs::read_dir(fixtures())
        .expect("fixtures")
        .map(|entry| entry.expect("entry").file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    let lines: Vec<String> = names
        .iter()
        .map(|file| format!("{}\t{file}\t{settings}", fixtures().join(file).display()))
        .collect();
    let list = std::env::temp_dir().join(format!("nitpicker-engine-atomic-{name}-{}.tsv", std::process::id()));
    std::fs::write(&list, lines.join("\n")).expect("list");
    let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["typescript-lint", "--rules", "require-atomic-updates", "--files"])
        .arg(&list)
        .output()
        .expect("engine runs");
    let _ = std::fs::remove_file(&list);
    assert!(output.status.success());
    sorted(lint_rows::rows(&output.stdout))
}

fn expected(name: &str) -> Vec<Row> {
    let file = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("expected")
        .join(format!("typescript-atomic-updates-{name}.json"));
    sorted(serde_json::from_str(&std::fs::read_to_string(file).expect("rows")).expect("json"))
}

#[test]
fn property_writes_are_reported_as_eslint_reports_them() {
    assert_eq!(
        engine_rows("require-atomic-updates.allowProperties=false", "properties"),
        expected("property-writes")
    );
}

#[test]
fn allowed_properties_leave_only_variable_writes() {
    assert_eq!(
        engine_rows("require-atomic-updates.allowProperties=true", "allowed"),
        expected("allowed-properties")
    );
}

#[test]
fn configured_globals_count_as_outer_variables() {
    let settings =
        format!("require-atomic-updates.allowProperties=false\trequire-atomic-updates.globals={NODE_GLOBALS}");
    assert_eq!(engine_rows(&settings, "globals"), expected("node-globals"));
}
