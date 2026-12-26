//! What a finding of `overwritten-optional-spread` says and where it points.
mod overwritten;

use overwritten::{assert_says, only};

const COMMAND: &str = "overwritten-optional-spread";
const REPORTED: &str = include_str!("overwritten/halves/reported.txt");
const DATES: &str = "a_start_and_an_end_date_in_a_query";

#[test]
fn it_says_which_half_is_lost_and_when() {
    let found = only(COMMAND, REPORTED, DATES);
    assert_says(&found, &["`createdAt`", "`gte`", "`from` and `to`", "`lte`"]);
}

#[test]
fn it_shows_the_two_halves_in_one_value_that_is_left_out_when_neither_is_given() {
    let found = only(COMMAND, REPORTED, DATES);
    let fix = "`...((from || to) && { createdAt: { ...(from && { gte: from }), ...(to && { lte: to }) } })`";
    assert_says(&found, &["one", fix]);
}

#[test]
fn the_fix_keeps_how_the_code_asks_for_each_value() {
    let found = only(COMMAND, REPORTED, "numbers_that_are_compared_with_undefined_and_null");
    let fix = "`...((minPrice !== undefined || maxPrice != null) && { price: { \
               ...(minPrice !== undefined && { gte: minPrice }), ...(maxPrice != null && { lte: maxPrice }) } })`";
    assert_says(&found, &["`price`", "`minPrice` and `maxPrice`", fix]);
}

#[test]
fn lists_of_conditions_are_told_to_go_into_one_list() {
    let found = only(COMMAND, REPORTED, "two_lists_of_alternatives");
    assert_says(&found, &["`$or`", "`hub` and `agency`", "`$and`"]);
    let found = only(COMMAND, REPORTED, "two_lists_of_conditions");
    assert_says(&found, &["`AND`", "`opts.ideaId` and `opts.taskId`", "one `AND`"]);
}

#[test]
fn four_limits_name_the_first_and_the_one_that_replaces_it() {
    let found = only(COMMAND, REPORTED, "four_limits_are_one_finding");
    assert_says(&found, &["`price`", "`lt`", "`q.lt` and `q.gt`", "`gt`"]);
}

#[test]
fn it_points_at_the_key_that_is_lost() {
    let found = only(COMMAND, REPORTED, DATES);
    assert_eq!((found["line"].as_u64(), found["column"].as_u64()), (Some(5), Some(21)));
}

#[test]
fn a_message_stays_the_same_when_the_code_moves() {
    let moved = REPORTED.replace(
        "--- src/orders.ts\n",
        "--- src/orders.ts\nconst first = 1;\nconst second = 2;\n",
    );
    let (before, after) = (only(COMMAND, REPORTED, DATES), only(COMMAND, &moved, DATES));
    assert_eq!(after["line"].as_u64(), Some(7));
    assert_eq!(after["message"], before["message"]);
}
