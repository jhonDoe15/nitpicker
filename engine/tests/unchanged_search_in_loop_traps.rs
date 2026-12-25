//! Code that `unchanged-search-in-loop` could easily read wrongly. Each test is a case of a file in
//! `unchanged_search`.
mod unchanged_search;

macro_rules! cases {
    ($($file:ident, $path:literal, $($name:ident)*;)*) => {
        $(mod $file {
            const CASES: &str = include_str!($path);

            $(#[test]
            fn $name() {
                crate::unchanged_search::assert_case(CASES, stringify!($name));
            })*

            #[test]
            fn every_case_of_the_file_has_a_test() {
                crate::unchanged_search::assert_all_tested(CASES, &[$(stringify!($name)),*]);
            }
        })*
    };
}

cases! {
    traps, "unchanged_search/traps.txt",
    a_getter_gives_the_list_that_the_loop_fills
    two_fields_hold_the_same_map
    a_default_in_the_head_of_the_loop_changes_the_graph
    defaults_that_only_read
    a_path_is_only_text
    an_installed_package_cannot_be_read
    a_pattern_with_memory
    a_pattern_without_memory
    an_iterator_is_used_up
    only_the_first_turn_gets_there
    a_function_that_follows_one_of_two_links
    a_function_that_may_follow_both_links
    a_function_that_calls_itself_gets_the_answer
    a_part_of_an_argument_is_changed;
    aliases, "unchanged_search/aliases.txt",
    a_method_gives_the_list_that_the_loop_fills
    a_list_taken_out_of_this
    a_list_or_the_one_that_was_handed_over
    a_getter_read_into_a_variable
    a_list_taken_out_of_a_new_object
    a_new_object_shares_its_list_with_the_graph
    a_generator_changes_the_graph_between_turns
    a_generator_method_changes_the_graph_between_turns
    a_generator_takes_edges_out_between_turns
    a_setter_changes_the_graph
    a_getter_changes_the_graph
    a_class_that_extends_this_one_changes_the_graph
    a_parameter_may_be_of_a_class_that_changes_the_graph
    a_store_of_a_package_has_a_get_of_its_own
    an_answer_compared_by_identity
    a_flag_made_from_itself
    a_variable_that_falls_back_to_itself
    a_choice_of_itself
    a_list_filtered_from_itself
    rows_made_before_the_loop_get_a_mark
    rows_of_text_get_a_mark
    a_copy_of_the_graph_grows
    a_generator_that_only_reads
    a_generator_kept_in_a_variable_changes_the_graph
    a_field_that_a_public_method_gives_out
    a_class_beside_this_one_has_the_same_method;
}
