use super::groups::{LintConfig, planned};
use serde::Deserialize;
use serde_json::value::RawValue;

/// A config as data, the files of a lint, and the plan that ESLint's own merge leads to, or why it refuses the config.
#[derive(Deserialize)]
struct Case {
    name: String,
    config: LintConfig,
    files: Vec<String>,
    #[serde(default)]
    decorated: Vec<String>,
    #[serde(default)]
    plan: Option<Box<RawValue>>,
    #[serde(default)]
    refused: Option<String>,
}

fn problem(case: &Case) -> Option<String> {
    let is_decorated = |file: &str| Ok(case.decorated.iter().any(|decorated| decorated == file));
    let plan = planned(&case.config, case.files.clone(), is_decorated);
    let text = plan.map(|plan| serde_json::to_string(&plan).expect("JSON"));
    match (text, &case.plan, &case.refused) {
        (Ok(plan), Some(expected), _) if plan == expected.get() => None,
        (Err(error), _, Some(reason)) if error == *reason => None,
        (Ok(plan), ..) => Some(format!("{}: {}", case.name, &plan[..plan.len().min(600)])),
        (Err(error), ..) => Some(format!("{}: {error}", case.name)),
    }
}

#[test]
fn plans_what_eslint_merges() {
    let given = std::env::var("NITPICKER_PLAN_CASES").map(|path| std::fs::read_to_string(path).expect("cases"));
    let cases = given.as_deref().unwrap_or(include_str!("cases.jsonl"));
    let cases = cases
        .lines()
        .map(|case| serde_json::from_str::<Case>(case).expect("a case"));
    let problems: Vec<String> = cases.filter_map(|case| problem(&case)).collect();
    assert!(
        problems.is_empty(),
        "{} differ, such as\n{}",
        problems.len(),
        problems[..problems.len().min(12)].join("\n")
    );
}
