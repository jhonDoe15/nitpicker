//! Which calls `unchanged-search-in-loop` reports. Each test is a case of a file in `unchanged_search`.
mod unchanged_search;

macro_rules! cases {
    ($file:ident, $path:literal, $($name:ident)*) => {
        mod $file {
            const CASES: &str = include_str!(concat!("unchanged_search/", $path));

            $(#[test]
            fn $name() {
                crate::unchanged_search::assert_case(CASES, stringify!($name));
            })*

            #[test]
            fn every_case_of_the_file_has_a_test() {
                crate::unchanged_search::assert_all_tested(CASES, &[$(stringify!($name)),*]);
            }
        }
    };
}

cases! {
    searches, "cases/searches.txt",
    a_list_of_places_still_to_visit
    a_set_or_list_that_grows_while_it_is_walked
    a_search_that_calls_itself_for_each_neighbour
    a_walk_that_calls_itself_for_each_child
    an_inner_function_that_calls_itself
    two_functions_that_call_each_other
    a_climb_that_searches_a_list_for_each_parent
    a_climb_through_a_map_costs_only_the_depth
    the_search_is_in_a_function_that_the_loop_calls
    one_pass_over_a_list_is_no_search_of_a_graph
    a_pass_inside_a_pass_is_no_search_of_a_graph
    a_list_that_is_only_emptied_is_one_pass
    a_walk_over_any_value_may_be_over_a_few_settings
    a_function_that_calls_itself_with_a_number_walks_nothing
    a_search_from_a_package_cannot_be_read
    a_binary_tree_has_two_children_to_visit
    a_chain_of_single_links_costs_only_its_length
    a_helper_that_takes_a_value_or_a_list_is_no_search
    values_written_over_while_they_are_walked_add_nothing
    trying_names_until_one_is_free_is_no_climb
}

cases! {
    loops, "cases/loops.txt",
    every_kind_of_loop
    every_list_method_that_runs_its_callback_for_each_element
    the_test_of_a_loop_is_worked_out_on_every_turn
    rows_of_a_component
    the_same_answer_only_in_the_inner_loop
    the_same_answer_in_both_loops_is_one_finding
    a_filter_before_the_call_leaves_many_turns
    a_loop_that_stops_at_the_answer_still_asks_until_then
    a_call_outside_the_loop_or_in_its_head_runs_once
    a_function_made_in_the_loop_runs_later
    a_method_called_map_on_something_that_is_no_list
    the_loop_ends_after_the_call
    only_one_element_gets_to_the_call
    the_answer_is_kept_from_the_first_turn
    an_endless_loop_does_not_say_how_often_it_turns
    callbacks_with_a_body
    other_ways_to_let_one_element_through
    each_loop_around_the_call_is_judged_alone
}

cases! {
    inputs, "cases/inputs.txt",
    inputs_that_stay_the_same
    an_input_made_by_a_function_of_the_project
    each_element_needs_its_own_answer
    the_start_moves_on_every_turn
    the_graph_is_replaced_or_grows_in_the_loop
    the_graph_changes_under_another_name
    an_element_of_the_graph_is_changed
    a_function_that_the_loop_calls_changes_the_graph
    a_function_we_cannot_read_gets_the_graph_or_a_part_of_it
    a_function_that_only_reads_the_graph_leaves_it_alone
    writes_to_something_else_leave_the_graph_alone
    a_graph_that_changes_only_before_and_after_the_loop
    the_seen_set_is_shared_by_all_turns
    other_code_may_run_between_two_turns
    waiting_outside_the_loop_changes_nothing
    an_input_that_is_asked_for_on_every_turn
    a_function_we_cannot_read_may_change_the_graph_without_getting_it
    a_function_made_in_the_loop_changes_the_graph
    a_copy_still_holds_the_old_parts
    an_outside_list_may_be_a_part_of_the_graph
    other_ways_to_write_to_the_graph
    an_input_that_reads_the_clock_or_chance
}

cases! {
    effects, "cases/effects.txt",
    the_search_writes_marks_into_the_graph
    the_search_counts_logs_or_calls_back
    a_test_handed_to_the_search
    the_answer_depends_on_the_time_or_on_chance
    a_search_that_waits_or_gives_its_answer_bit_by_bit
    a_search_that_remembers_its_answers
    the_search_reads_a_variable_that_the_loop_changes
    the_search_reads_a_constant_beside_it
    a_search_that_throws_gives_the_same_error_on_the_first_turn
}

cases! {
    sizes, "cases/sizes.txt",
    a_loop_with_a_few_fixed_turns
    a_written_list_with_more_elements_from_outside
    a_graph_written_out_in_the_code
    lists_made_from_a_few_fixed_elements
    a_function_that_holds_the_written_graph_itself
}

cases! {
    results, "cases/results.txt",
    the_answer_is_only_read
    a_number_or_text_can_be_kept_by_every_element
    a_new_object_that_lasts_one_turn_may_hold_the_answer
    each_element_changes_its_own_answer
    each_element_keeps_its_own_answer
    a_function_we_cannot_read_gets_the_answer
    the_answer_is_changed_right_after_the_call
    an_answer_handed_to_a_component
}

cases! {
    files, "cases/files.txt",
    renamed_default_and_forwarded_imports
    an_import_through_a_path_alias
    a_javascript_file
    a_method_of_the_same_class
    a_method_of_the_same_class_whose_field_changes
    a_method_of_a_class_of_the_project
    a_function_that_may_be_any_of_several
    another_function_of_the_same_name
    tests_stories_and_mocks_are_left_alone
}

cases! {
    realistic, "realistic.txt",
    a_planner_that_reads_a_graph_of_goals
    a_build_tool_that_reads_the_projects_of_a_repository
    a_folder_tree_in_a_react_app
}
