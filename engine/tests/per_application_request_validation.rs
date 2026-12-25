//! Repositories with several applications: each one needs a pipe of its own, and has its own settings.
mod request_validation;

const CASES: &str = include_str!("request_validation/cases/applications.txt");

request_cases! { CASES:
    an_application_without_a_pipe_is_reported_beside_one_with_a_pipe,
    handlers_are_found_through_nested_modules,
    resolvers_are_found_among_the_providers_of_a_module,
    a_handler_file_for_a_function_platform_needs_its_own_pipe,
    a_pipe_provided_in_a_module_of_one_application_does_not_reach_another,
    what_one_application_takes_from_a_package_says_nothing_about_another,
    the_settings_of_one_pipe_do_not_count_for_another_application,
    a_class_that_two_applications_take_is_reported_once_when_one_of_them_lets_it_through,
    a_parameter_decorator_of_the_project_checks_no_other_parameter,
    a_script_that_starts_the_application_without_serving_it_needs_no_pipe,
    a_module_that_both_applications_take_may_provide_the_pipe,
    a_shared_function_may_set_the_pipe_up,
    a_module_that_adds_things_when_it_runs_may_provide_the_pipe,
    a_package_that_an_application_takes_a_module_from_may_provide_the_pipe,
    a_handler_that_an_application_only_shares_an_index_file_with_is_not_its_own,
    a_handler_that_no_application_names_belongs_to_no_application,
    a_handler_that_no_application_names_is_judged_by_the_settings_of_all,
    a_script_that_never_closes_the_application_does_not_serve_it_either,
    settings_in_a_file_that_both_applications_import_count_for_both,
    settings_that_are_read_when_the_application_starts_are_unclear,
    one_application_with_modules_of_a_package_takes_only_the_handlers_it_names,
    one_application_whose_modules_cannot_be_read_takes_every_handler,
    one_application_whose_modules_cannot_be_read_leaves_the_handlers_of_another_start,
}
