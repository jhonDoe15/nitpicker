mod repeated_block;

use repeated_block::{Files, blocks, class, findings, projects, script};
use std::fmt::Write;
use std::time::{Duration, Instant};

const SCRIPTS: [&str; 3] = ["orders", "people", "rooms"];
const CLASSES: [&str; 3] = ["Orders", "People", "Rooms"];
const LIMIT: Duration = Duration::from_secs(10);

#[test]
fn script_blocks_below_the_clone_check_are_reported() {
    blocks(include_str!("repeated_block_limits/script-reported.txt"), script, SCRIPTS);
}

#[test]
fn script_blocks_of_the_clone_check_or_that_only_pass_on_stay_silent() {
    blocks(include_str!("repeated_block_limits/script-silent.txt"), script, SCRIPTS);
}

#[test]
fn java_blocks_below_the_clone_check_are_reported() {
    blocks(include_str!("repeated_block_limits/java-reported.txt"), class, CLASSES);
}

#[test]
fn java_blocks_of_the_clone_check_stay_silent() {
    blocks(include_str!("repeated_block_limits/java-silent.txt"), class, CLASSES);
}

#[test]
fn script_projects_leave_elements_and_hook_logic_alone() {
    projects(include_str!("repeated_block_limits/script-projects.txt"));
}

#[test]
fn java_projects_compare_fields_and_types_of_the_file() {
    projects(include_str!("repeated_block_limits/java-projects.txt"));
}

fn within_the_limit(files: &Files) -> usize {
    let start = Instant::now();
    let found = findings(files).len();
    assert!(start.elapsed() < LIMIT, "{:?} for {} files", start.elapsed(), files.len());
    found
}

fn nested(times: usize, open: &str, inner: &str, close: &str) -> String {
    format!("{}{inner}{}", open.repeat(times), close.repeat(times))
}

#[test]
fn sixty_callbacks_inside_each_other_are_read_in_a_short_time() {
    let block = format!("  {};", nested(60, "store.watch(page, (row) => { ", "store.keep(row);", " })"));
    let files = SCRIPTS.iter().map(|name| script(name, &block)).collect();
    assert_eq!(within_the_limit(&files), 0);
}

#[test]
fn forty_conditions_inside_each_other_are_read_in_a_short_time() {
    let way = "if (request.open()) { request.next(); } else { ";
    let block = format!("    {}", nested(40, way, "store.keep(rows.size() + 1);", " }"));
    let files = CLASSES.iter().map(|name| class(name, &block)).collect();
    assert_eq!(within_the_limit(&files), 3);
}

#[test]
fn a_line_written_six_thousand_times_is_compared_in_a_short_time() {
    let line = "const results = data ?? { rows: [], perPage: 10, page: 1, pages: Math.max(page, 1) };";
    let file = |number: usize| {
        let mut text = String::new();
        for place in 0..20 {
            let own = number * 20 + place;
            let head = format!("export function show{own}(data, page, store) {{\n  store.open{own}();");
            writeln!(text, "{head}\n  {line}\n  store.keep{own}(results);\n}}").expect("a written function");
        }
        (format!("src/show{number}.ts"), text)
    };
    assert_eq!(within_the_limit(&(0..300).map(file).collect()), 300);
}
