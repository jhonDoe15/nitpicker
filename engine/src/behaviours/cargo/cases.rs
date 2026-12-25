use super::super::Answer;
use super::{answer, of_requirement};
use serde::Deserialize;
use std::collections::BTreeMap;

const VERSIONS: &str = "<2.0.0 || >=5.0.0 <6.0.0";

#[derive(Deserialize)]
struct RangeCase {
    range: String,
    answer: Answer,
}

#[derive(Deserialize)]
struct SourceCase {
    name: String,
    library: String,
    source: String,
    files: BTreeMap<String, String>,
    answer: Answer,
}

#[test]
fn requirements_answer_as_the_cases_say() {
    let cases = include_str!("../../../../shared/library-behaviours/fixtures/cargo-range-cases.json");
    let cases: Vec<RangeCase> = serde_json::from_str(cases).expect("valid");
    for RangeCase { range, answer } in cases {
        assert_eq!(of_requirement(Some(&range), &[], VERSIONS), answer, "{range:?}");
    }
}

#[test]
fn source_files_answer_as_the_cases_say() {
    let cases = include_str!("../../../../shared/library-behaviours/fixtures/cargo-source-cases.json");
    let cases: Vec<SourceCase> = serde_json::from_str(cases).expect("valid");
    for (at, case) in cases.into_iter().enumerate() {
        let root = std::env::temp_dir().join(format!("nitpicker-crates-{}-{at}", std::process::id()));
        for (file, content) in &case.files {
            let path = root.join(file);
            std::fs::create_dir_all(path.parent().expect("a parent")).expect("a folder");
            std::fs::write(path, content).expect("a file");
        }
        let found = answer(&root.join(&case.source), &case.library, VERSIONS);
        std::fs::remove_dir_all(&root).expect("removed");
        assert_eq!(found, case.answer, "{}", case.name);
    }
}
