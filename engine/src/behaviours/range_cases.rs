use super::{Answer, range};
use serde::Deserialize;

#[derive(Deserialize)]
struct Case {
    versions: String,
    version: Option<String>,
    answer: Answer,
}

#[test]
fn ranges_answer_as_the_shared_cases_say() {
    let cases: Vec<Case> = serde_json::from_str(include_str!(
        "../../../shared/library-behaviours/fixtures/range-cases.json"
    ))
    .expect("range-cases.json is valid");
    for Case {
        versions,
        version,
        answer,
    } in cases
    {
        assert_eq!(
            range::answer(&versions, version.as_deref()),
            answer,
            "{version:?} in {versions}"
        );
    }
}
