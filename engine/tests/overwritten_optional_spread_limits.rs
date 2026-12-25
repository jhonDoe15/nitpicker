//! Further places where `overwritten-optional-spread` has to stay silent, or has to report.
mod overwritten;

const COMMAND: &str = "overwritten-optional-spread";

overwritten_cases! {
    crate::COMMAND, silent, "halves/limits.txt",
    two_values_of_an_enum
    two_ranges_of_one_number
    one_is_refused_in_an_earlier_branch
    the_key_is_assigned_later
    one_is_set_when_the_other_is_missing
    the_other_input_is_read_by_a_second_condition
    one_input_given_by_two_names
    exactly_one_is_demanded_by_comparing_both
    both_are_refused_by_an_assertion
    a_written_type_allows_only_one
    exactly_one_is_demanded_with_single_negations
    exactly_one_is_demanded_with_boolean_calls
    exactly_one_is_demanded_by_comparing_with_undefined
}

overwritten_cases! {
    crate::COMMAND, reported, "halves/defaults.txt",
    both_are_given_a_default_when_neither_is_given
    an_assertion_that_asks_for_something_else
    an_order_by_two_columns
    two_equal_values_leave_early
    two_values_are_asserted_to_differ
    assertions_that_allow_both
    an_assertion_about_the_order_of_both
}

#[test]
fn an_order_is_put_into_one_list_without_code() {
    let cases = include_str!("overwritten/halves/defaults.txt");
    let found = overwritten::only(COMMAND, cases, "an_order_by_two_columns");
    overwritten::assert_says(
        &found,
        &["`orderBy`", "`start`", "into one list, in the order that counts."],
    );
}
