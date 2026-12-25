//! The rules without types whose answer depends on the version of a library, on small projects that name a version. The
//! ESLint rules are tested with the same cases in `library-versions.test.mts`.
mod lint_rows;
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;
use std::process::Command;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Case {
    name: String,
    rule: String,
    #[serde(default)]
    restores_all: bool,
    files: BTreeMap<String, Value>,
    #[serde(default = "test_file")]
    source: String,
    code: Vec<String>,
    reports: Vec<String>,
}

fn test_file() -> String {
    "src/a.test.ts".to_string()
}

const CASES: &str = include_str!("../../shared/library-behaviours/fixtures/rule-cases.json");

#[test]
fn rules_answer_for_the_version_a_project_uses() {
    let cases: Vec<Case> = serde_json::from_str(CASES).expect("rule-cases.json is valid");
    let root = std::env::temp_dir().join(format!("nitpicker-engine-library-versions-{}", std::process::id()));
    for (at, case) in cases.iter().enumerate() {
        let project = root.join(at.to_string());
        let source = project.join(&case.source);
        let written = case
            .files
            .iter()
            .map(|(file, content)| (project.join(file), content.to_string()));
        for (path, content) in written.chain([(source.clone(), case.code.join("\n"))]) {
            std::fs::create_dir_all(path.parent().expect("a parent")).expect("a folder");
            std::fs::write(path, content).expect("a file");
        }
        let list = project.join("files.tsv");
        std::fs::write(
            &list,
            format!(
                "{}\t{}\t{}.restores-all={}",
                source.display(),
                case.source,
                case.rule,
                case.restores_all
            ),
        )
        .expect("a list");
        let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
            .args(["typescript-lint", "--rules", &case.rule, "--files"])
            .arg(&list)
            .output()
            .expect("engine runs");
        assert!(output.status.success(), "{}", case.name);
        let found: Vec<Vec<Value>> = lint_rows::rows(&output.stdout);
        let messages: Vec<&str> = found.iter().filter_map(|row| row[4].as_str()).collect();
        let as_expected = messages.len() == case.reports.len()
            && messages
                .iter()
                .zip(&case.reports)
                .all(|(message, start)| message.starts_with(start));
        assert!(as_expected, "{}: {messages:?}", case.name);
    }
    std::fs::remove_dir_all(&root).ok();
}
