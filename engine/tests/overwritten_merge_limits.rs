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
}
