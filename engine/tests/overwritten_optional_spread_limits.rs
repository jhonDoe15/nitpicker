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
}

overwritten_cases! {
    crate::COMMAND, reported, "halves/defaults.txt",
    both_are_given_a_default_when_neither_is_given
}
