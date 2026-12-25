//! Which places `overwritten-merge` reports. Each test is a case of a file in `overwritten/merges`.
mod overwritten;

const COMMAND: &str = "overwritten-merge";

overwritten_cases! {
    crate::COMMAND, reported, "merges/reported.txt",
    headers_of_a_request_helper
    options_that_may_be_missing
    an_empty_object_stands_in_for_missing_headers
    other_settings_stand_between_the_two
    the_merged_headers_have_a_name
    the_named_headers_get_another_one_before_they_are_used
    the_headers_are_taken_out_under_a_name_but_stay_in_the_options
    options_are_given_a_default_before
    headers_merged_by_a_function
    headers_merged_by_assign
    a_choice_between_merged_headers_and_new_ones
    the_id_that_a_filter_has_to_have
    default_options_of_a_client
    plugins_added_to_a_list
    options_in_a_field_of_the_class
    the_options_are_part_of_a_larger_object
    a_date_made_from_the_text_of_a_row
    a_trimmed_name
    a_value_that_should_win_over_the_old_one
    a_new_value_in_one_case
    a_handler_that_also_calls_the_one_of_the_caller
    the_class_names_of_a_component
    the_style_of_a_component
    a_click_handler_of_a_component
    two_merged_keys_are_two_findings
    another_key_after_the_options_saves_nothing
    assertions_and_quotes_change_nothing
    a_component_that_may_also_be_switched_off_by_a_rule
    a_hook_that_refreshes_and_then_tells_the_caller
    every_level_of_nested_settings_is_lost
}

overwritten_cases! {
    crate::COMMAND, silent, "merges/silent.txt",
    the_options_come_first
    the_headers_are_taken_out_of_the_options
    the_headers_are_taken_out_in_the_parameter
    a_component_that_takes_its_class_name_out
    the_merged_value_is_set_again_after_the_options
    the_headers_are_removed_from_the_options_before
    the_options_are_replaced_after_the_merge
    the_merged_headers_are_written_into_the_options
    a_call_that_leaves_the_headers_out
    a_default_that_the_caller_may_replace
    a_value_that_falls_back_to_a_default
    an_unchanged_value_is_only_written_twice
    new_headers_only_when_the_caller_has_none
    a_default_that_depends_on_another_option
    the_same_key_of_another_object
    the_same_key_deeper_in_the_options
    a_part_of_the_options_that_does_not_hold_the_headers
    an_inner_variable_of_the_same_name
    the_spread_belongs_to_the_inner_object
    a_key_that_is_computed
    a_component_whose_props_come_first
    a_test_may_write_it
    a_default_after_two_other_sources
    a_copy_to_which_nothing_is_added
    a_handler_that_only_calls_the_one_of_the_caller
    a_function_that_may_give_the_value_back_unchanged
}

overwritten_cases! {
    crate::COMMAND, realistic, "merges/realistic.txt",
    a_client_with_good_and_bad_helpers
    a_dialog_with_good_and_bad_parts
}
