//! What a finding of `overwritten-merge` says and where it points.
mod overwritten;

use overwritten::{assert_says, only};

const COMMAND: &str = "overwritten-merge";
const REPORTED: &str = include_str!("overwritten/merges/reported.txt");
const HEADERS: &str = "headers_of_a_request_helper";

#[test]
fn it_says_what_replaces_the_value_and_where_to_move_it() {
    let found = only(COMMAND, REPORTED, HEADERS);
    assert_says(
        &found,
        &[
            "`headers`",
            "`options.headers`",
            "`...options`",
            "Move `headers` after `...options`",
        ],
    );
}

#[test]
fn a_named_value_is_moved_too() {
    let found = only(
        COMMAND,
        REPORTED,
        "the_named_headers_get_another_one_before_they_are_used",
    );
    assert_says(
        &found,
        &["`headers`", "`options.headers`", "Move `headers` after `...options`"],
    );
}

#[test]
fn options_with_a_longer_name_are_written_in_full() {
    let found = only(COMMAND, REPORTED, "options_in_a_field_of_the_class");
    assert_says(
        &found,
        &[
            "`retry`",
            "`this.options.retry`",
            "Move `retry` after `...this.options`",
        ],
    );
}

#[test]
fn a_component_is_told_in_its_own_syntax() {
    let found = only(COMMAND, REPORTED, "the_class_names_of_a_component");
    assert_says(
        &found,
        &[
            "`className`",
            "`props.className`",
            "Move `className` after `{...props}`",
        ],
    );
}

#[test]
fn it_points_at_the_key() {
    let found = only(COMMAND, REPORTED, HEADERS);
    assert_eq!((found["line"].as_u64(), found["column"].as_u64()), (Some(4), Some(5)));
    let found = only(COMMAND, REPORTED, "the_class_names_of_a_component");
    assert_eq!((found["line"].as_u64(), found["column"].as_u64()), (Some(4), Some(10)));
}

#[test]
fn a_message_stays_the_same_when_the_code_moves() {
    let moved = REPORTED.replace(
        "--- src/api.ts\n",
        "--- src/api.ts\nconst first = 1;\nconst second = 2;\n",
    );
    let (before, after) = (only(COMMAND, REPORTED, HEADERS), only(COMMAND, &moved, HEADERS));
    assert_eq!(after["line"].as_u64(), Some(6));
    assert_eq!(after["message"], before["message"]);
}
