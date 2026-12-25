//! What a finding of `rescanned-stream-text` says and where it points.
mod rescanned_stream;

use rescanned_stream::findings;
use serde_json::Value;

const LENGTH: &str = include_str!("rescanned_stream/cases/length.txt");
const LINES: &str = include_str!("rescanned_stream/cases/lines.txt");

fn only(cases: &str, name: &str) -> Value {
    let mut found = findings(cases, name);
    assert_eq!(found.len(), 1, "{found:?}");
    found.remove(0)
}

fn assert_says(finding: &Value, parts: &[&str]) {
    let message = finding["message"].as_str().expect("message");
    for part in parts {
        assert!(message.contains(part), "`{part}` is missing from: {message}");
    }
}

#[test]
fn a_text_that_is_searched_again_is_told_to_search_the_new_chunk_only() {
    let found = only(LINES, "json_lines_of_a_child_process_searched_from_the_start");
    assert_says(
        &found,
        &[
            "`kept`",
            "`indexOf`",
            "for every chunk",
            "Search only the new chunk",
            "join them once",
        ],
    );
}

#[test]
fn a_text_that_is_split_again_names_that_call() {
    let found = only(LINES, "json_lines_of_a_socket_split_as_a_whole");
    assert_says(
        &found,
        &["`buffer`", "`split`", "for every chunk", "Search only the new chunk"],
    );
}

#[test]
fn a_place_to_go_on_from_is_said_to_be_no_help() {
    let found = only(LINES, "a_place_to_go_on_from_does_not_save_the_copy_of_the_text");
    assert_says(
        &found,
        &[
            "`kept`",
            "`indexOf`",
            "copies the whole text",
            "Search only the new chunk",
        ],
    );
}

#[test]
fn bytes_are_told_to_wait_in_a_list_until_there_are_enough() {
    let found = only(LENGTH, "bytes_joined_until_a_binary_length_of_four_bytes_is_met");
    assert_says(
        &found,
        &[
            "`pending`",
            "`Buffer.concat`",
            "for every chunk",
            "in a list",
            "join them once",
        ],
    );
}

#[test]
fn bytes_copied_by_hand_are_not_said_to_be_joined_by_a_call() {
    let found = only(LENGTH, "bytes_copied_by_hand_into_a_larger_array_for_every_chunk");
    assert_says(
        &found,
        &["`kept`", "copied", "for every chunk", "in a list", "join them once"],
    );
    assert!(!found["message"].as_str().expect("message").contains("Buffer.concat"));
}

#[test]
fn a_header_that_is_looked_for_again_is_told_to_remember_the_length() {
    let found = only(LENGTH, "text_whose_header_is_looked_for_again_with_every_chunk");
    assert_says(
        &found,
        &["`this.text`", "`indexOf`", "for every chunk", "Remember the length"],
    );
}

#[test]
fn a_text_that_is_parsed_again_is_told_to_wait_for_its_end() {
    let found = only(LINES, "a_request_body_parsed_again_until_it_is_complete");
    assert_says(&found, &["`body`", "`JSON.parse`", "for every chunk", "once", "end"]);
}

#[test]
fn a_finding_points_at_the_start_of_the_place_that_adds_the_chunk() {
    let found = only(LINES, "json_lines_of_a_child_process_searched_from_the_start");
    assert_eq!((found["line"].as_u64(), found["column"].as_u64()), (Some(7), Some(5)));
}

#[test]
fn a_message_stays_the_same_when_the_code_moves() {
    let name = "json_lines_of_a_child_process_searched_from_the_start";
    let moved = LINES.replace(
        "--- src/worker.ts\n",
        "--- src/worker.ts\nconst first = 1;\nconst second = 2;\n",
    );
    let (before, after) = (only(LINES, name), only(&moved, name));
    assert_eq!(after["line"].as_u64(), Some(9));
    assert_eq!(after["message"], before["message"]);
}
