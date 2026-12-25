//! Further places where `overwritten-merge` has to stay silent, taken from the shape of public code.
mod overwritten;

const COMMAND: &str = "overwritten-merge";

overwritten_cases! {
    crate::COMMAND, silent, "merges/limits.txt",
    a_name_that_is_read_only_where_the_options_have_it
    a_source_that_is_read_only_where_the_props_have_it
    a_list_of_the_options_that_is_filled_in_place
    a_later_spread_sets_the_preferred_value_again
    a_label_that_is_read_in_brackets
    a_flag_that_is_converted
    a_list_that_is_only_copied
    a_fallback_that_is_converted
    a_source_that_is_assigned_to_in_between
    a_source_that_is_changed_by_reflection_in_between
    a_function_that_only_passes_the_call_on
}

overwritten_cases! {
    crate::COMMAND, reported, "merges/further.txt",
    a_handler_that_is_declared_as_a_function
    a_handler_that_is_remembered
    a_style_that_is_remembered
}
