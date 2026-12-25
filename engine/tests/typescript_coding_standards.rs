//! The coding-standards rules on fixtures, compared with what the ESLint rules reported for the same files
//! (`parity/typescript-lint-expected.mts` with the rule names). Findings that wait on a policy question of the
//! caller are left out (side-effect imports among them): the fixtures are not under a source root, so the JavaScript
//! side answers no to all of them.
mod lint_rows;
use std::path::Path;
use std::process::Command;

type Row = Vec<serde_json::Value>;

const RULES: &str = concat!(
    "no-external-executables-in-unit-tests,no-internal-module-mocks,no-wait-for-with-fake-timers,preserve-error-cause,",
    "require-error-listener,structured-catch-logging,time-unit-mismatch,no-throw,no-module-level-let,no-process-globals-outside-main-guard,report-module-load-effects"
);

fn sorted(mut rows: Vec<Row>) -> Vec<Row> {
    rows.sort_by_key(|row| serde_json::to_string(row).expect("text"));
    rows
}

fn trimmed(mut row: Row) -> Row {
    while row.last().is_some_and(serde_json::Value::is_null) {
        row.pop();
    }
    row
}

#[test]
fn coding_standards_findings_match_the_plugin() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let fixtures = root.join("fixtures").join("typescript-coding-standards");
    let mut names: Vec<String> = std::fs::read_dir(&fixtures)
        .expect("fixtures")
        .map(|entry| entry.expect("entry").file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    let list = std::env::temp_dir().join(format!("nitpicker-engine-coding-standards-{}.tsv", std::process::id()));
    let lines: Vec<String> = names
        .iter()
        .map(|name| format!("{}\t{name}", fixtures.join(name).display()))
        .collect();
    std::fs::write(&list, lines.join("\n")).expect("list");
    let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["typescript-lint", "--rules", RULES, "--files"])
        .arg(&list)
        .output()
        .expect("engine runs");
    let _ = std::fs::remove_file(&list);
    assert!(output.status.success());
    let rows: Vec<Row> = lint_rows::rows(&output.stdout);
    let is_asked = |row: &Row| row.get(7).is_some_and(|conditions| !conditions.is_null());
    let asked = rows.iter().filter(|row| is_asked(row)).count();
    let found = sorted(rows.into_iter().filter(|row| !is_asked(row)).map(trimmed).collect());
    let expected: Vec<Row> = serde_json::from_str(
        &std::fs::read_to_string(root.join("expected").join("typescript-coding-standards.json")).expect("expected"),
    )
    .expect("json");
    assert_eq!(found, sorted(expected));
    assert!(
        asked > 0,
        "the module-mock fixture reports candidates for the caller to decide"
    );
}

/// One catch with thousands of statements must cost time linear in its size: the rules once rescanned every reference of
/// the caught variables for each call, and a generated catch body stalled the run (the engine call has no deadline).
#[test]
fn one_very_large_catch_block_stays_linear() {
    const STATEMENTS: usize = 8000;
    let directory = std::env::temp_dir().join(format!("nitpicker-engine-large-catch-{}", std::process::id()));
    std::fs::create_dir_all(&directory).expect("directory");
    let source = directory.join("large.ts");
    let body = (0..STATEMENTS)
        .map(|n| format!("logger.error(e.message); const a{n} = e; new AppError(\"m\", a{n});"))
        .collect::<Vec<_>>()
        .join("\n");
    std::fs::write(&source, format!("try {{ run(); }} catch (e) {{\n{body}\n}}\n")).expect("source");
    let list = directory.join("files.tsv");
    std::fs::write(&list, format!("{}\tlarge.ts", source.display())).expect("list");
    let found = directory.join("found.json");
    let mut child = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args([
            "typescript-lint",
            "--rules",
            "preserve-error-cause,structured-catch-logging",
            "--files",
        ])
        .arg(&list)
        .stdout(std::fs::File::create(&found).expect("output file"))
        .spawn()
        .expect("engine runs");
    let started = std::time::Instant::now();
    let finished = loop {
        if child.try_wait().expect("wait").is_some() {
            break true;
        }
        if started.elapsed() > std::time::Duration::from_secs(20) {
            let _ = child.kill();
            break false;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    };
    assert!(finished, "{STATEMENTS} statements in one catch took longer than 20 s");
    let rows: Vec<Row> = lint_rows::rows(std::fs::read(&found).expect("output"));
    let _ = std::fs::remove_dir_all(&directory);
    assert_eq!(rows.len(), STATEMENTS, "each logger.error(e.message) is reported once");
}
