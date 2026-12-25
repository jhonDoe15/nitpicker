//! Which places `overwritten-optional-spread` reports. Each test is a case of a file in `overwritten/halves`.
mod overwritten;

const COMMAND: &str = "overwritten-optional-spread";

overwritten_cases! {
    crate::COMMAND, reported, "halves/reported.txt",
    a_start_and_an_end_date_in_a_query
    the_same_written_with_a_choice_and_an_empty_object
    the_empty_object_comes_first_when_the_value_is_missing
    an_empty_object_after_an_or
    dates_read_from_the_fields_of_one_object
    other_filters_stand_between_the_two
    the_end_comes_before_the_start
    numbers_that_are_compared_with_undefined_and_null
    numbers_that_are_checked_by_their_type
    each_date_is_first_checked_to_be_a_date
    operators_with_a_dollar_sign
    operators_that_are_computed_keys
    a_smallest_and_a_largest_value_by_name
    wanted_ids_and_an_id_to_leave_out
    wanted_and_unwanted_states
    two_lists_of_alternatives
    two_lists_of_conditions
    four_limits_are_one_finding
    two_keys_that_each_lose_a_half
    a_condition_that_both_share_does_not_keep_them_apart
    the_spreads_are_first_kept_in_constants
    a_quoted_key_is_the_same_key
    type_assertions_and_brackets_change_nothing
    a_spread_that_sets_more_keys
    a_check_of_their_order_does_not_refuse_both
    an_early_answer_when_neither_is_given
}

overwritten_cases! {
    crate::COMMAND, apart, "halves/apart.txt",
    a_condition_and_its_opposite
    two_values_of_one_variable
    two_audiences_that_name_different_relations
    every_combination_is_written_out
    the_second_only_counts_without_the_first
    both_given_is_refused_before
    both_given_is_handled_in_a_branch_of_its_own
    the_second_value_is_only_set_without_the_first
    spreads_in_two_different_objects
    one_object_inside_the_other
    two_different_keys
    keys_that_are_computed_from_two_names
}

overwritten_cases! {
    crate::COMMAND, kept, "halves/kept.txt",
    both_halves_inside_one_value
    the_second_value_repeats_the_first_half
    a_later_spread_has_both_halves
    the_key_is_set_again_for_good
    a_plain_value_that_a_later_one_replaces
    a_single_id_or_a_list_of_ids
    two_ways_to_name_one_tag
    the_same_limit_given_in_two_ways
    an_exact_name_or_a_part_of_it
    a_default_that_the_choice_of_the_user_replaces
    a_fixed_period_that_a_given_date_replaces
    a_value_that_is_always_there_and_one_that_may_replace_it
    two_kinds_of_request_body
    two_ways_to_sign_in
    styles_for_two_states
    a_value_whose_parts_are_not_visible
    lists_under_a_key_that_is_no_condition
    a_test_may_write_it
}

overwritten_cases! {
    crate::COMMAND, realistic, "halves/realistic.txt",
    a_search_with_many_filters
    a_route_with_a_right_and_a_wrong_query
}
