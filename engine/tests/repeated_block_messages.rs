mod repeated_block;

use repeated_block::{Files, class, findings, script};
use std::time::{Duration, Instant};

const RESULTS: &str = "  const results = data ?? { rows: [], perPage: 10, page: 1, pages: Math.max(page, 1) };";
const REMOVAL: &str = "  if (page.includes(data)) {
    page.splice(page.indexOf(data), 1);
  } else {
    page.push(data);
  }";
const LIMIT: Duration = Duration::from_secs(10);

fn scripts(block: &str, names: &[&str]) -> Files {
    names.iter().map(|name| script(name, block)).collect()
}

fn classes(block: &str) -> Files {
    ["Orders", "People", "Rooms"]
        .iter()
        .map(|name| class(name, block))
        .collect()
}

#[test]
fn one_line_in_three_files_names_the_two_others() {
    let advice = "Move it into one function and call it from each.";
    let expected = [
        format!("src/orders.ts:3:3 This line is also written in `src/people.ts` and `src/rooms.ts`. {advice}"),
        format!("src/people.ts:3:3 This line is also written in `src/orders.ts` and `src/rooms.ts`. {advice}"),
        format!("src/rooms.ts:3:3 This line is also written in `src/orders.ts` and `src/people.ts`. {advice}"),
    ];
    assert_eq!(findings(&scripts(RESULTS, &["orders", "people", "rooms"])), expected);
}

#[test]
fn three_other_files_are_all_named() {
    let told = findings(&scripts(REMOVAL, &["a", "b", "c", "d"]));
    let others = "`src/b.ts`, `src/c.ts` and `src/d.ts`";
    let advice = "Move them into one function and call it from each.";
    assert_eq!(told.len(), 4);
    assert_eq!(
        told[0],
        format!("src/a.ts:3:3 These 5 lines are also written in {others}. {advice}")
    );
}

#[test]
fn a_fourth_other_file_is_counted() {
    let told = findings(&scripts(REMOVAL, &["a", "b", "c", "d", "e"]));
    let others = "`src/b.ts`, `src/c.ts`, `src/d.ts` and 1 more file";
    let advice = "Move them into one function and call it from each.";
    assert_eq!(told.len(), 5);
    assert_eq!(
        told[0],
        format!("src/a.ts:3:3 These 5 lines are also written in {others}. {advice}")
    );
}

#[test]
fn further_files_are_counted() {
    let told = findings(&scripts(REMOVAL, &["a", "b", "c", "d", "e", "f"]));
    let others = "`src/b.ts`, `src/c.ts`, `src/d.ts` and 2 more files";
    let advice = "Move them into one function and call it from each.";
    assert_eq!(told.len(), 6);
    assert_eq!(
        told[0],
        format!("src/a.ts:3:3 These 5 lines are also written in {others}. {advice}")
    );
}

#[test]
fn layout_comments_and_trailing_commas_do_not_hide_a_copy() {
    let wrapped = "  // nothing loaded yet
  const results = data ?? {
    rows: [],
    perPage: 10,
    page: 1,
    pages: Math.max(page, 1),
  };";
    let told = findings(&vec![
        script("orders", RESULTS),
        script("people", wrapped),
        script("rooms", RESULTS),
    ]);
    let places: Vec<&str> = told.iter().map(|line| line.split(' ').next().expect("place")).collect();
    assert_eq!(places, ["src/orders.ts:3:3", "src/people.ts:4:3", "src/rooms.ts:3:3"]);
    assert!(told[1].contains(" These 6 lines are also written in "), "{}", told[1]);
}

fn within_the_limit(files: &Files) -> usize {
    let start = Instant::now();
    let found = findings(files).len();
    assert!(
        start.elapsed() < LIMIT,
        "{:?} for {} files",
        start.elapsed(),
        files.len()
    );
    found
}

#[test]
fn thirty_script_calls_on_one_line_are_read_in_a_short_time() {
    let block = format!(
        "  const shown = data.rows{}.filter((row) => row.open);",
        ".at(page)".repeat(30)
    );
    assert_eq!(within_the_limit(&scripts(&block, &["orders", "people", "rooms"])), 3);
}

#[test]
fn thirty_java_calls_on_one_line_are_read_in_a_short_time() {
    let block = format!(
        "    Object shown = request{}.filter(row -> row.open());",
        ".at(rows)".repeat(30)
    );
    assert_eq!(within_the_limit(&classes(&block)), 3);
}

#[test]
fn four_hundred_calls_on_lines_of_their_own_are_read_in_a_short_time_and_left_to_the_clone_check() {
    let script_block = format!(
        "  const shown = data.rows{};",
        "\n    .filter((row) => row.open)".repeat(400)
    );
    let java_block = format!(
        "    Object shown = rows.stream(){};",
        "\n      .filter(row -> row.open())".repeat(400)
    );
    assert_eq!(
        within_the_limit(&scripts(&script_block, &["orders", "people", "rooms"])),
        0
    );
    assert_eq!(within_the_limit(&classes(&java_block)), 0);
}

#[test]
fn a_variable_that_is_changed_many_times_is_read_in_a_short_time_and_left_to_the_clone_check() {
    let step = "  if (page.next) page = page.next(page, data);\n";
    let block = format!("  let page = data.page;\n{}", step.repeat(40)).replace("page", "held");
    assert_eq!(within_the_limit(&scripts(&block, &["orders", "people", "rooms"])), 0);
}
