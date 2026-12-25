//! Code that `unchanged-search-in-loop` could easily read wrongly. Each test is a case of `unchanged_search/traps.txt`.
mod unchanged_search;

const CASES: &str = include_str!("unchanged_search/traps.txt");

macro_rules! cases {
    ($($name:ident)*) => {
        $(#[test]
        fn $name() {
            unchanged_search::assert_case(CASES, stringify!($name));
        })*

        #[test]
        fn every_case_of_the_file_has_a_test() {
            unchanged_search::assert_all_tested(CASES, &[$(stringify!($name)),*]);
        }
    };
}

cases! {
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
    a_part_of_an_argument_is_changed
}
