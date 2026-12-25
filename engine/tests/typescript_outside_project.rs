//! Runs typed rules on files a tsconfig leaves out, against a real TypeScript 7 compiler when one is
//! installed, and compares the findings and fixes with what the ESLint-plugin rules give without types
//! (`NITPICKER_PARITY_FIXES=1 node engine/parity/typescript-typed-rule-expected.mts - <list> <out> <rule>`, the rows
//! of all rules in one file).
mod lint_rows;
use std::path::Path;
use std::process::Command;

#[path = "support/compiler.rs"]
mod compiler;

type Row = Vec<serde_json::Value>;

const LOGIC: [&str; 3] = [
    "typescript-any-boolean-logic",
    "typescript-boolean-logic",
    "typescript-shorter-boolean-logic",
];
const LOGIC_RULES: &str = "simpler-boolean-logic,shorter-boolean-logic,no-presence-truthiness";
/// The rules that answer without types, but for `no-service-locator`, which runs only in programs.
const NAMED_RULES: [&str; 17] = [
    "no-accumulator-concat",
    "no-array-spread-arguments",
    "no-dropped-delegate-result",
    "no-dual-write",
    "no-io-in-loop",
    "no-known-value-widening",
    "no-loaded-rows-saved-back",
    "no-local-time-zone",
    "no-lookup-per-element",
    "no-query-per-parent",
    "no-remote-call-in-transaction",
    "no-remote-call-under-lock",
    "no-retry-without-idempotency",
    "no-stale-retry-after-conflict",
    "no-unisolated-job-loop",
    "no-unknown-in-domain",
    "no-whole-rows-for-one-value",
];
const OUTSIDE: &str = "the file is not in the TypeScript project";

fn listed(fixtures: &Path, folders: &[&str]) -> Vec<String> {
    let mut lines = Vec::new();
    for folder in folders {
        let entries = std::fs::read_dir(fixtures.join(folder).join("src")).expect("sources");
        let names = entries.map(|entry| entry.expect("entry").file_name().to_string_lossy().into_owned());
        lines.extend(names.map(|name| {
            let shown = format!("{folder}/src/{name}");
            format!("{}\t{shown}", fixtures.join(&shown).display())
        }));
    }
    lines.sort();
    lines
}

fn sorted(mut rows: Vec<Row>) -> Vec<Row> {
    rows.sort_by_key(|row| serde_json::to_string(row).expect("text"));
    rows
}

/// Checks the folders' files as files outside a project, and compares the findings with the expected ones.
fn compare(name: &str, folders: &[&str], rules: &str) -> Vec<Row> {
    let Some(compiler) = compiler::installed() else {
        eprintln!("no TypeScript 7 compiler installed; files outside the project not compared");
        return Vec::new();
    };
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let work = std::env::temp_dir().join(format!("nitpicker-engine-{name}-{}", std::process::id()));
    std::fs::create_dir_all(work.join("src")).expect("folder");
    std::fs::write(work.join("src/in.ts"), "export const a = 1;\n").expect("source");
    let project = work.join("tsconfig.json");
    let config = r#"{ "compilerOptions": { "types": [], "lib": ["ES2022"] }, "include": ["src"] }"#;
    std::fs::write(&project, config).expect("config");
    let list = work.join("list.tsv");
    let lines = listed(&root.join("fixtures"), folders);
    std::fs::write(&list, lines.join("\n")).expect("list");
    let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["typescript-lint", "--rules", rules, "--files"])
        .arg(&list)
        .arg("--compiler")
        .arg(compiler)
        .arg("--project")
        .arg(&project)
        .output()
        .expect("engine runs");
    let _ = std::fs::remove_dir_all(&work);
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let rows: Vec<Row> = lint_rows::rows(&output.stdout);
    let (marked, found): (Vec<Row>, Vec<Row>) = rows.into_iter().partition(|row| row[1] == "!types");
    assert_eq!(marked.len(), lines.len(), "every file still says that it has no types");
    assert!(marked.iter().all(|row| row[4] == OUTSIDE), "{marked:?}");
    let expected = std::fs::read_to_string(root.join(format!("expected/{name}.json"))).expect("expected");
    let expected: Vec<Row> = serde_json::from_str(&expected).expect("json");
    assert_eq!(sorted(found), sorted(expected.clone()));
    expected
}

#[test]
fn files_outside_the_project_get_the_findings_the_rules_have_without_types() {
    let expected = compare("typescript-outside-project", &LOGIC, LOGIC_RULES);
    assert!(expected.is_empty() || expected.iter().any(|row| row[1] == "nitpicker/shorter-boolean-logic"));
}

/// Calls, repositories, transactions and lists are then known by their names and imports only.
#[test]
fn rules_about_calls_answer_from_names_and_imports_without_types() {
    let expected = compare(
        "typescript-without-types",
        &["typescript-without-types"],
        &NAMED_RULES.join(","),
    );
    let reports = |rule: &&str| expected.iter().any(|row| row[1] == format!("nitpicker/{rule}"));
    assert!(
        expected.is_empty() || NAMED_RULES.iter().all(|rule| reports(&rule)),
        "{expected:?}"
    );
}
