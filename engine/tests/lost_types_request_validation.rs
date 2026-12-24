//! Handler parameters whose written type is gone in the compiled code, so that no pipe can find the rules.
mod request_validation;

const CASES: &str = include_str!("request_validation/cases/lost-types.txt");

request_cases! { CASES:
    a_type_only_import_leaves_no_class_to_check,
    a_single_name_imported_as_a_type_leaves_no_class_to_check,
    a_partial_type_is_no_class,
    picked_and_omitted_types_are_no_classes,
    a_type_built_on_a_class_is_no_class,
    a_type_that_runs_over_several_lines_is_read_whole,
    a_choice_of_two_classes_is_no_class,
    undefined_beside_a_class_hides_it_under_strict_null_checks,
    strict_null_checks_are_found_in_a_configuration_that_is_extended,
    a_pipe_that_is_not_told_the_class_does_not_help,
    a_lost_class_is_reported_once_and_not_followed,
    without_any_pipe_the_application_is_reported_and_not_each_type,
    undefined_beside_a_class_changes_nothing_without_strict_null_checks,
    a_project_that_does_not_say_whether_null_checks_are_strict_is_unclear,
    an_optional_parameter_keeps_its_class_under_strict_null_checks,
    a_pipe_that_is_told_the_class_checks_it,
    a_pipe_of_the_project_may_check_the_value,
    a_decorator_that_may_bring_a_pipe_leaves_a_lost_type_unclear,
    a_project_pipe_for_all_handlers_may_check_the_value,
    a_lost_type_checked_by_hand_is_left_alone,
    a_lost_type_without_rules_loses_nothing,
    only_the_fields_that_are_left_count_for_picked_and_omitted_types,
    a_class_beside_something_else_than_a_class_is_unclear,
    a_type_whose_meaning_stands_elsewhere_is_unclear,
    a_type_parameter_is_not_the_class_of_the_same_name,
    a_parameter_that_is_not_read_from_the_request_is_left_alone,
    loose_null_checks_in_an_extended_configuration_stay_loose,
    the_nearest_configuration_says_whether_null_checks_are_strict,
}
