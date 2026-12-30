//! The layouts and paths that `preset/layout.mts` answers too.
use super::Layout;
use crate::typescript::runner::policy::Policy;
use rayon::prelude::*;
use serde::Deserialize;
use serde_json::{Value, json};
use std::path::Path;

const CASES: &str = include_str!("../../../../../languages/typescript/preset/layout/test-support/layout-cases.json");
const PROJECT: &str = "$PROJECT";
const ROOT: &str = if cfg!(windows) {
    "C:/work/project"
} else {
    "/work/project"
};
const OTHER_ROOTS: [&str; 3] = ["packages/a", "./", "."];
const FIXTURE_NAMES: [&str; 3] = ["", "orders/a.ts", "b+(c)"];

#[derive(Deserialize)]
struct Case {
    name: String,
    policy: Value,
    lists: Value,
    answers: Vec<String>,
}

#[derive(Deserialize)]
struct Cases {
    files: Vec<String>,
    layouts: Vec<Case>,
}

/// The layout's lists and settings. A pattern the project does not have is left out, as in the cases.
fn lists(policy: &Policy, layout: &Layout) -> Value {
    let (globs, files) = (&layout.globs, &layout.test_files);
    let mut lists = json!({
        "testFiles": {
            "include": files.include,
            "exclude": files.exclude,
            "includeRegexes": files.include_regexes,
            "excludeRegexes": files.exclude_regexes,
        },
        "javascript": layout.javascript,
        "colocatedTests": layout.colocated_tests,
        "extensions": layout.extensions.code,
        "entryExtensions": layout.extensions.entries,
        "formatExtensions": layout.extensions.formatted,
        "sourceRoots": layout.source_roots,
        "sourceRoot": layout.source_root,
        "testRoots": layout.test_roots,
        "executedTestRoots": layout.executed_test_roots,
        "graphRoots": layout.graph_roots,
        "graphIncludeOnly": layout.graph_include_only,
        "exclude": policy.exclude(),
        "excludedGlobs": globs.excluded,
        "hiddenGlobs": globs.hidden,
        "lintIgnoredGlobs": globs.lint_ignored,
        "runtimeExcludedGlobs": globs.runtime_excluded,
        "testSupportGlobs": globs.test_support,
        "sourceGlobs": globs.sources,
        "testGlobs": globs.tests,
        "runnerSourceTestGlobs": globs.runner_source_tests,
        "runnableTestGlobs": globs.runnable_tests,
        "sourceTestDirectoryGlobs": globs.source_test_directories,
        "unitTestGlobs": globs.unit_tests,
        "endToEndGlobs": globs.end_to_end,
        "excludePattern": layout.exclude_pattern,
        "generatedFilePattern": layout.generated_file_pattern,
    });
    if let Value::Object(fields) = &mut lists {
        fields.retain(|_, value| !value.is_null());
    }
    lists
}

fn answer(layout: &Layout, written: &str) -> String {
    let file = &written.replacen(PROJECT, ROOT, 1);
    let verdicts = [
        layout.is_excluded(file),
        layout.is_generated_path(file),
        layout.is_fixture_path(file),
        layout.is_test_path(file),
        layout.is_test_file(file),
        layout.is_runner_test_file(file),
        layout.is_runnable_test_file(file),
        layout.is_source_file(file),
        layout.is_end_to_end_test(file),
    ];
    let elsewhere = OTHER_ROOTS.map(|root| layout.is_source_under_root(file, root));
    let fixtures = FIXTURE_NAMES.map(|name| layout.is_test_fixture(file, name));
    let bits: String = verdicts
        .into_iter()
        .chain(elsewhere)
        .chain(fixtures)
        .map(|verdict| if verdict { '1' } else { '0' })
        .collect();
    let path = layout.source_path_of(file);
    format!(
        "{bits} {} {}",
        layout.source_root_of(file).unwrap_or("-"),
        path.as_deref().unwrap_or("-")
    )
}

fn check(cases: &Cases) {
    for case in &cases.layouts {
        let policy = Policy::parse(&case.policy.to_string()).expect("a policy");
        let layout = Layout::resolve(&policy, Path::new(ROOT)).expect("a layout");
        assert_eq!(lists(&policy, &layout), case.lists, "{}", case.name);
        let differences: Vec<String> = cases
            .files
            .par_iter()
            .zip(&case.answers)
            .map(|(file, expected)| (file, answer(&layout, file), expected))
            .filter(|(_, found, expected)| found != *expected)
            .map(|(file, found, expected)| format!("{file:?}: {found}, not {expected}"))
            .collect();
        assert!(
            differences.is_empty(),
            "{}: {} differ\n{}",
            case.name,
            differences.len(),
            differences.iter().take(20).cloned().collect::<Vec<_>>().join("\n")
        );
    }
}

#[test]
fn resolves_what_the_typescript_resolves() {
    check(&serde_json::from_str(CASES).expect("layout cases"));
}

#[test]
fn resolves_the_cases_of_a_file() {
    if let Some(file) = std::env::var_os("NITPICKER_LAYOUT_CASES") {
        let text = std::fs::read_to_string(file).expect("the cases");
        let cases: Cases = serde_json::from_str(&text).expect("layout cases");
        let started = std::time::Instant::now();
        check(&cases);
        eprintln!(
            "{} paths x {} layouts: {:?}",
            cases.files.len(),
            cases.layouts.len(),
            started.elapsed()
        );
    }
}

#[test]
fn names_a_pattern_it_cannot_read() {
    let refused = |policy: Value| {
        let policy = Policy::parse(&policy.to_string()).expect("a policy");
        Layout::resolve(&policy, Path::new(ROOT))
            .map(|_| ())
            .expect_err("no layout")
    };
    let tests = |field: &str, pattern: &str| {
        let mut files = json!({ "include": [], "exclude": [], "includeRegexes": [], "excludeRegexes": [] });
        files[field] = json!([pattern]);
        json!({ "tools": { "tests": { "testFiles": files } } })
    };
    assert_eq!(
        refused(tests("includeRegexes", "(a")),
        "the test file pattern \"(a\" is not one the engine can read"
    );
    assert_eq!(
        refused(tests("include", "")),
        "the test file pattern \"\" is not one the engine can read"
    );
    assert_eq!(
        refused(json!({ "exclude": ["{a"] })),
        "Invalid glob \"{a\": a \"{\" is never closed"
    );
}
