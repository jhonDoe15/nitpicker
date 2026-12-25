//! Applications a review of the check built: false alarms it raised and classes it lost sight of.
mod request_validation;

const CASES: &str = include_str!("request_validation/cases/reviewed.txt");

request_cases! { CASES:
    a_check_of_the_project_may_reach_gateways_single_handlers_and_connections,
    a_build_config_that_disagrees_on_null_checks_leaves_the_class,
    a_pipe_that_a_function_registers_may_come_before_the_connection,
    a_template_that_cannot_be_parsed_hides_only_missing_pipes,
    a_last_field_without_a_semicolon_is_not_a_check_by_hand,
    module_settings_that_stand_in_a_name_are_unclear,
    a_module_built_as_an_object_is_followed,
    a_type_of_the_file_named_like_a_helper_is_its_own,
}
