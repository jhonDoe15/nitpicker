//! False alarms and misses of `undefined-client-env` that a review on public projects found, and the cases around them.
mod client_env;

use client_env::{assert_case, findings};

const LOADING: &str = include_str!("client_env/cases/hardened/loading.txt");

fn assert_every_case(cases: &str) {
    let named = cases.lines().filter_map(|line| line.strip_prefix("=== "));
    let wrong: Vec<String> = named
        .filter_map(|name| {
            let answer = std::panic::catch_unwind(|| assert_case(cases, name)).err()?;
            Some(
                answer
                    .downcast_ref::<String>()
                    .cloned()
                    .unwrap_or_else(|| name.to_string()),
            )
        })
        .collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

fn message(cases: &str, name: &str) -> String {
    findings(cases, name)[0]["message"]
        .as_str()
        .expect("message")
        .to_string()
}

#[test]
fn a_module_that_loads_in_the_browser_is_judged_by_what_its_statements_do() {
    assert_every_case(LOADING);
}

#[test]
fn only_files_that_reach_the_browser_are_judged() {
    assert_every_case(include_str!("client_env/cases/hardened/entries.txt"));
}

#[test]
fn code_that_the_browser_runs_is_told_from_code_that_it_does_not() {
    assert_every_case(include_str!("client_env/cases/hardened/code.txt"));
}

#[test]
fn variables_that_the_tools_around_the_app_provide_are_there() {
    assert_every_case(include_str!("client_env/cases/hardened/bundlers.txt"));
}

#[test]
fn a_value_counts_only_while_no_code_changes_it() {
    assert_every_case(include_str!("client_env/cases/hardened/changes.txt"));
}

#[test]
fn a_crash_names_the_other_variables_that_the_same_check_wants() {
    let crash = message(LOADING, "a_schema_of_many_names_is_one_crash");
    assert!(
        crash.contains("`A_URL` is undefined in the browser, like `B_URL`, `C_URL`,"),
        "{crash}"
    );
}

#[test]
fn a_public_name_that_stops_the_module_is_not_told_to_get_the_prefix_it_has() {
    let crash = message(LOADING, "a_public_name_that_a_helper_looks_up_stops_the_module");
    assert!(
        crash.contains("throws") && crash.contains("spelled out `process.env.NEXT_PUBLIC_API`"),
        "{crash}"
    );
    assert!(!crash.contains("puts only variables that start with"), "{crash}");
}
