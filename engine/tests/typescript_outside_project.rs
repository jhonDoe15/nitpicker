//! Runs the boolean-logic rules on files a tsconfig leaves out, against a real TypeScript 7 compiler when one is
//! installed, and compares the findings and fixes with what the ESLint-plugin rules give without types
//! (`NITPICKER_PARITY_FIXES=1 node engine/parity/typescript-typed-rule-expected.mts - <list> <out> <rule>`, the rows
//! of both rules in one file).
use std::path::Path;
use std::process::Command;

#[path = "support/compiler.rs"]
mod compiler;

type Row = Vec<serde_json::Value>;

const FOLDERS: [&str; 2] = ["typescript-boolean-logic", "typescript-shorter-boolean-logic"];
const RULES: &str = "simpler-boolean-logic,shorter-boolean-logic,no-presence-truthiness";
const OUTSIDE: &str = "the file is not in the TypeScript project";

fn listed(fixtures: &Path) -> Vec<String> {
    let mut lines = Vec::new();
    for folder in FOLDERS {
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

#[test]
fn files_outside_the_project_get_the_findings_the_rules_have_without_types() {
    let Some(compiler) = compiler::installed() else {
        eprintln!("no TypeScript 7 compiler installed; files outside the project not compared");
        return;
    };
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let work = std::env::temp_dir().join(format!("nitpicker-engine-outside-project-{}", std::process::id()));
    std::fs::create_dir_all(work.join("src")).expect("folder");
    std::fs::write(work.join("src/in.ts"), "export const a = 1;\n").expect("source");
    let project = work.join("tsconfig.json");
    let config = r#"{ "compilerOptions": { "types": [], "lib": ["ES2022"] }, "include": ["src"] }"#;
    std::fs::write(&project, config).expect("config");
    let list = work.join("list.tsv");
    let lines = listed(&root.join("fixtures"));
    std::fs::write(&list, lines.join("\n")).expect("list");
    let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["typescript-lint", "--format", "legacy", "--rules", RULES, "--files"])
        .arg(&list)
        .arg("--compiler")
        .arg(compiler)
        .arg("--project")
        .arg(&project)
        .output()
        .expect("engine runs");
    let _ = std::fs::remove_dir_all(&work);
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let rows: Vec<Row> = serde_json::from_slice(&output.stdout).expect("json");
    let (marked, found): (Vec<Row>, Vec<Row>) = rows.into_iter().partition(|row| row[1] == "!types");
    assert_eq!(marked.len(), lines.len(), "every file still says that it has no types");
    assert!(marked.iter().all(|row| row[4] == OUTSIDE), "{marked:?}");
    let expected = std::fs::read_to_string(root.join("expected/typescript-outside-project.json")).expect("expected");
    let expected: Vec<Row> = serde_json::from_str(&expected).expect("json");
    assert!(expected.iter().any(|row| row[1] == "nitpicker/shorter-boolean-logic"));
    assert_eq!(sorted(found), sorted(expected));
}
