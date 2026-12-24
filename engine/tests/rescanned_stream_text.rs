//! Which places `rescanned-stream-text` reports. Each test is a case of a file in `rescanned_stream/cases`.
mod rescanned_stream;

macro_rules! cases {
    ($file:ident, $path:literal, $($name:ident)*) => {
        mod $file {
            const CASES: &str = include_str!(concat!("rescanned_stream/cases/", $path));

            $(#[test]
            fn $name() {
                crate::rescanned_stream::assert_case(CASES, stringify!($name));
            })*

            #[test]
            fn every_case_of_the_file_has_a_test() {
                crate::rescanned_stream::assert_all_tested(CASES, &[$(stringify!($name)),*]);
            }
        }
    };
}

cases! {
    length, "length.txt",
    bytes_joined_for_every_chunk_until_a_length_header_is_met
    bytes_joined_until_a_binary_length_of_four_bytes_is_met
    the_first_chunk_kept_as_it_is_and_the_others_joined_to_it
    bytes_copied_by_hand_into_a_larger_array_for_every_chunk
    bytes_joined_by_a_helper_of_that_name
    text_whose_header_is_looked_for_again_with_every_chunk
    text_whose_length_is_remembered_is_only_joined_once
    chunks_in_a_list_joined_when_the_length_is_met_are_fine
    a_length_of_two_bytes_or_less_keeps_every_message_short
    a_length_that_is_refused_above_a_small_limit_keeps_every_message_short
    parts_of_a_size_that_the_code_chose_do_not_grow_with_the_stream
    a_size_that_the_caller_asks_for_says_nothing_about_the_data
    a_body_that_is_only_collected_is_another_matter
    a_buffer_that_doubles_its_room_copies_little
    bytes_joined_only_when_enough_have_arrived
    a_number_of_four_bytes_that_is_no_length
    a_length_that_is_refused_only_above_many_megabytes_can_be_long
}

cases! {
    lines, "lines.txt",
    json_lines_of_a_child_process_searched_from_the_start
    json_lines_of_a_socket_split_as_a_whole
    json_lines_of_a_file_read_in_a_loop
    json_lines_of_the_standard_input
    json_lines_kept_as_bytes_are_joined_for_every_chunk
    a_handler_in_a_method_and_a_parser_in_another
    a_handler_that_is_named_and_a_text_in_an_object
    a_place_to_go_on_from_does_not_save_the_copy_of_the_text
    a_limit_of_many_megabytes_still_lets_a_long_line_through
    a_warning_about_a_long_line_does_not_stop_it
    a_request_body_parsed_again_until_it_is_complete
    messages_without_a_separator_parsed_again_until_they_are_complete
    other_output_between_the_messages_changes_nothing
    a_look_at_the_end_of_the_kept_text_copies_it_too
}

cases! {
    size, "size.txt",
    lines_that_are_no_messages_are_short
    json_in_some_part_of_a_line_says_nothing_about_its_length
    json_of_something_else_in_the_handler_says_nothing_about_the_line
    events_sent_by_a_server_are_small
    events_from_a_socket_are_small_too
    json_lines_of_a_web_response_are_often_a_few_words
    a_parser_that_does_not_show_where_its_text_comes_from
    a_small_limit_on_the_kept_text_bounds_the_cost
    a_limit_from_another_module_may_be_small
    a_text_that_is_cut_to_its_last_part_stays_short
    a_count_of_all_bytes_with_a_small_limit_bounds_the_cost
    a_line_that_says_a_child_is_ready_comes_once
    one_answer_after_which_nobody_listens_any_more
    a_child_that_prints_one_small_object_when_it_is_ready
    the_arguments_of_a_tool_call_that_a_model_writes_are_short
    a_test_may_read_as_it_likes
    a_prefix_of_events_taken_off_in_another_function
    a_small_limit_that_is_tested_before_the_chunk_is_added
    a_small_limit_that_tells_the_owner_and_leaves
    a_limit_that_the_caller_may_set
    sources_that_only_have_the_name_of_one
    an_answer_of_a_model_shown_while_it_arrives
}

cases! {
    fast, "fast.txt",
    only_the_new_chunk_is_searched
    the_kept_text_is_added_to_without_a_look_inside
    the_kept_text_is_searched_only_when_the_chunk_ends_a_line
    bytes_joined_before_the_chunk_is_looked_at_are_copied_all_the_same
    a_check_of_the_chunk_for_something_else_saves_nothing
    a_text_that_is_parsed_when_the_stream_ends
    a_reader_that_finds_the_lines_itself
    a_text_that_starts_anew_with_every_chunk
    a_loop_over_a_list_in_memory_is_no_stream
    bytes_joined_only_when_the_chunk_ends_a_line
}

cases! {
    realistic, "realistic.txt",
    a_language_client_with_a_state_a_log_and_events
    a_search_server_with_one_reader_for_results_and_one_for_errors
}

cases! {
    more, "more.txt",
    the_chunk_spread_into_a_new_array_with_the_kept_bytes
    bytes_joined_under_another_name_first
    a_handler_that_is_a_bound_method
    a_handler_that_is_a_property_of_a_class
    a_length_that_is_forgotten_until_the_header_is_found
    a_text_that_is_always_cut_to_its_last_part
    an_answer_emptied_once_it_parses_without_a_visible_source
    a_text_that_a_function_is_handed_and_returns
    a_length_that_is_known_is_no_limit
    a_child_started_with_cross_spawn
    a_length_kept_in_a_member_of_that_name
    the_output_of_a_process_behind_a_type_of_the_file
    lines_that_are_only_a_number_by_their_type
    lines_typed_with_a_string_can_be_long
    functions_that_hand_the_chunk_to_each_other
    text_or_bytes_turned_into_text_first
}
