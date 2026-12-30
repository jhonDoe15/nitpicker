//! What a run says whose compiler cannot answer.
use super::super::reads::Reads;
use super::super::rows;
use super::{PRIVATE, case};
use crate::project::exceptions::Exceptions;
use serde_json::json;

/// The checks that say they could not run for a project with this source file.
fn failed(source: &str) -> Vec<String> {
    let case = case("", &[("package.json", PRIVATE), ("src/main.ts", source)], &json!({}));
    let judged = rows(&case.project, &Exceptions::default(), Reads::default).expect("rows");
    assert!(judged.rows.is_empty(), "nothing is judged without the compiler");
    judged.failures.into_iter().map(|row| row.message).collect()
}

#[test]
fn the_check_of_unused_options_fails_only_where_it_has_something_to_check() {
    let design = "design-signals could not run: no compiler";
    let unused = "unused-api could not run: no compiler";
    assert_eq!(failed("export const answer = 42;\n"), [design]);
    let options = "interface Options { tone: string }\nexport function paint(options: Options) { return options; }\n";
    assert_eq!(failed(options), [unused, design]);
}
