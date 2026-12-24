//! `no-misplaced-middleware` (#5016) over `fixtures/middlewareorder`; the ESLint rule's test reads the same files.
use std::path::Path;
use std::process::Command;

#[test]
fn only_middleware_that_cannot_take_effect_is_reported() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/middlewareorder");
    let list = std::env::temp_dir().join(format!("nitpicker-engine-middleware-{}.tsv", std::process::id()));
    let kept = std::fs::read_dir(&fixtures).expect("fixtures").filter_map(|entry| {
        let name = entry.expect("entry").file_name().to_string_lossy().into_owned();
        name.starts_with("kept-").then_some(name)
    });
    let named = ["late.ts", "handlers.js", "fine.js"].map(String::from);
    let files: Vec<String> = named.into_iter().chain(kept).collect();
    let lines: Vec<String> = files
        .iter()
        .map(|file| format!("{}\t{file}", fixtures.join(file).display()))
        .collect();
    std::fs::write(&list, lines.join("\n")).expect("list");
    let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args([
            "typescript-lint",
            "--format",
            "legacy",
            "--rules",
            "no-misplaced-middleware",
            "--files",
        ])
        .arg(&list)
        .output()
        .expect("engine runs");
    let _ = std::fs::remove_file(&list);
    assert!(output.status.success());
    let rows: Vec<Vec<serde_json::Value>> = serde_json::from_slice(&output.stdout).expect("json");
    let mut found: Vec<(&str, u64)> = rows
        .iter()
        .map(|row| (row[0].as_str().expect("file"), row[2].as_u64().expect("line")))
        .collect();
    found.sort_unstable();
    assert_eq!(
        found,
        [
            ("handlers.js", 4),
            ("handlers.js", 5),
            ("handlers.js", 7),
            ("late.ts", 8)
        ]
    );
}
