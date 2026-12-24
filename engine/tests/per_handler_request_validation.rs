//! Applications that put the pipe on single handlers and controllers, and forget it on others.
mod request_validation;

const CASES: &str = include_str!("request_validation/cases/handlers.txt");

request_cases! { CASES:
    a_handler_without_a_pipe_is_reported_where_another_has_one,
    a_controller_without_a_pipe_is_reported_where_another_has_one,
    a_pipe_on_one_parameter_does_not_reach_the_next,
    a_decorator_that_brings_no_pipe_does_not_hide_a_missing_one,
    a_list_without_a_pipe_needs_the_pipe_for_lists,
    a_pipe_for_the_whole_application_reaches_every_handler,
    a_pipe_on_a_controller_reaches_the_controllers_that_extend_it,
    a_controller_that_extends_one_from_a_package_may_have_a_pipe,
    a_decorator_that_may_bring_a_pipe_is_unclear,
    a_handler_with_a_pipe_of_the_project_is_left_alone,
    a_pipe_of_the_project_for_all_handlers_is_unclear,
    a_handler_that_checks_by_hand_needs_no_pipe,
    a_handler_that_takes_nothing_with_rules_needs_no_pipe,
    a_lost_type_without_a_pipe_needs_the_pipe_first,
    a_pipe_on_a_controller_reaches_the_handlers_it_takes_over,
}
