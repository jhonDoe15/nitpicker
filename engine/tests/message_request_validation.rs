//! Handlers of microservice and websocket messages, which the pipes of an application often do not reach.
mod request_validation;

const CASES: &str = include_str!("request_validation/cases/messages.txt");

request_cases! { CASES:
    a_microservice_without_a_pipe_checks_no_message,
    nested_rules_of_a_message_are_followed,
    a_message_that_is_a_list_or_no_class_loses_its_rules,
    a_connected_microservice_does_not_take_over_the_pipes,
    a_connected_microservice_that_refuses_the_settings_has_no_pipe,
    a_pipe_provided_in_a_module_does_not_reach_a_connected_microservice,
    a_pipe_registered_after_the_connection_comes_too_late,
    requests_and_messages_without_a_pipe_are_two_findings,
    a_websocket_message_is_not_reached_by_the_pipes_of_the_application,
    a_pipe_for_the_application_would_not_help_a_websocket_message,
    from_nestjs_12_the_pipes_of_the_application_reach_a_gateway,
    a_gateway_of_an_unknown_version_is_left_alone,
    nested_rules_of_a_websocket_message_are_followed_behind_its_pipe,
    a_connected_microservice_that_inherits_the_pipes_checks_messages,
    a_pipe_from_a_module_is_inherited_whatever_the_order,
    a_pipe_on_the_connected_microservice_itself_is_left_alone,
    settings_that_stand_in_a_variable_are_unclear,
    a_message_handler_with_its_own_pipe_needs_no_other,
    a_connected_microservice_without_rules_to_run_is_left_alone,
    a_websocket_handler_with_its_own_pipe_needs_no_other,
    only_the_message_of_a_websocket_handler_is_read,
    jobs_and_events_inside_the_application_are_not_messages,
    a_message_handler_without_a_pipe_is_reported_where_another_has_one,
    a_connection_that_waits_for_the_start_takes_a_later_pipe,
    a_pipe_set_up_in_another_file_may_come_before_the_connection,
    a_connection_made_in_another_file_may_come_after_the_pipe,
}
