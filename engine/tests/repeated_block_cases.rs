mod repeated_block;

use repeated_block::{blocks, class, projects, script};

const SCRIPTS: [&str; 3] = ["orders", "people", "rooms"];
const CLASSES: [&str; 3] = ["Orders", "People", "Rooms"];

#[test]
fn logic_written_in_three_script_files_is_reported() {
    blocks(include_str!("repeated_block/reported/script.txt"), script, SCRIPTS);
}

#[test]
fn logic_written_in_three_java_files_is_reported() {
    blocks(include_str!("repeated_block/reported/java.txt"), class, CLASSES);
}

#[test]
fn whole_script_projects_report_only_what_is_worth_sharing() {
    projects(include_str!("repeated_block/projects/script.txt"));
}

#[test]
fn whole_java_projects_report_only_what_is_worth_sharing() {
    projects(include_str!("repeated_block/projects/java.txt"));
}

#[test]
fn script_calls_that_only_pass_values_on_stay_silent() {
    blocks(include_str!("repeated_block/silent/script-calls.txt"), script, SCRIPTS);
}

#[test]
fn script_blocks_that_do_not_fit_one_function_stay_silent() {
    blocks(include_str!("repeated_block/silent/script-shape.txt"), script, SCRIPTS);
}

#[test]
fn script_files_that_must_repeat_or_mean_something_else_stay_silent() {
    projects(include_str!("repeated_block/silent/script-projects.txt"));
}

#[test]
fn java_blocks_without_logic_or_with_a_tie_to_their_class_stay_silent() {
    blocks(include_str!("repeated_block/silent/java.txt"), class, CLASSES);
}

#[test]
fn equal_java_names_with_another_meaning_stay_silent() {
    projects(include_str!("repeated_block/silent/java-names.txt"));
}

#[test]
fn java_files_that_must_repeat_stay_silent() {
    projects(include_str!("repeated_block/silent/java-files.txt"));
}
