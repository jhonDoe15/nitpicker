//! Which reads of the environment `undefined-client-env` reports. Each test is a case of a file in `client_env/cases`.
mod client_env;

macro_rules! cases {
    ($file:ident, $path:literal, $($name:ident)*) => {
        mod $file {
            const CASES: &str = include_str!(concat!("client_env/cases/", $path));

            $(#[test]
            fn $name() {
                crate::client_env::assert_case(CASES, stringify!($name));
            })*

            #[test]
            fn every_case_of_the_file_has_a_test() {
                crate::client_env::assert_all_tested(CASES, &[$(stringify!($name)),*]);
            }
        }
    };
}

cases! {
    reads, "reads.txt",
    the_environment_exported_from_another_module_is_empty
    a_default_parameter_that_holds_the_environment_is_empty
    a_default_parameter_is_not_used_when_the_caller_hands_in_its_own
    the_environment_handed_to_a_function_that_reads_a_public_name_is_empty
    a_copy_of_the_environment_is_empty
    a_schema_from_another_module_gets_an_empty_environment
    the_environment_of_the_process_module_is_empty
    a_public_variable_that_every_or_some_build_replaces_is_fine
    a_private_variable_is_undefined_however_it_is_written
    a_name_in_lower_or_mixed_case_is_private_too
    a_variable_that_the_host_sets_is_private_too
    a_private_name_handed_to_a_lookup_helper_is_reported_at_the_call
    a_name_handed_to_a_helper_that_reads_no_environment_is_fine
    a_private_name_handed_over_with_a_value_for_when_it_is_missing_is_fine
    a_lookup_that_a_package_does_at_run_time_is_fine
    names_in_types_text_and_writes_are_no_reads
    a_public_name_of_another_bundler_is_private_in_next
    names_of_several_bundlers_side_by_side_are_meant_for_each
    a_copy_of_the_environment_that_spells_the_public_names_out_is_fine
    names_that_tools_set_or_that_only_tune_logging_are_left_alone
}

cases! {
    fallbacks, "fallbacks.txt",
    a_fallback_to_the_developers_machine_is_wrong_for_every_user
    the_usual_base_url_helper_that_asks_for_the_browser_first_is_fine
    a_path_of_the_same_site_is_meant_for_the_browser
    an_address_that_only_contains_the_word_location_is_no_browser_value
    a_client_module_never_gets_the_value_so_its_fallback_always_wins
    a_shared_module_with_a_real_default_works_on_both_sides
    an_empty_fallback_hides_the_missing_value
    a_default_for_development_leaves_production_without_a_value
    a_flag_worked_out_in_a_shared_module_is_always_off_in_the_browser
    a_public_variable_on_either_side_serves_the_browser
    code_that_asks_whether_there_is_a_process_expects_none
}

cases! {
    shared, "shared.txt",
    a_request_client_gets_no_address
    a_request_client_that_no_browser_code_uses_is_fine
    a_setting_taken_out_of_a_shared_object_is_missing
    a_setting_taken_out_of_what_a_function_returns_is_missing
    other_settings_of_a_shared_object_are_fine
    only_the_methods_that_browser_code_calls_run_there
    what_a_class_sets_up_and_calls_itself_runs_with_it
    a_module_that_throws_without_its_variable_breaks_every_importer
    a_module_behind_a_barrel_loads_with_it
    a_check_of_the_environment_on_load_breaks_every_importer
    a_module_that_loads_without_its_variable_is_fine
    a_module_imported_for_its_types_never_loads
    a_checked_environment_package_keeps_server_names_to_itself
    a_module_that_needs_node_never_reaches_the_browser
    a_package_of_the_same_repository_runs_in_the_app_that_imports_it
    an_environment_module_that_validates_each_side_on_its_own_is_fine
    a_check_on_load_that_passes_without_the_variable_is_fine
    a_checked_result_that_throws_on_load_breaks_every_importer
    a_value_used_on_load_as_if_it_were_there_breaks_every_importer
    a_type_imported_without_the_word_type_never_loads_its_module
    an_unused_module_of_a_package_without_side_effects_is_dropped
    settings_of_a_call_that_sends_no_requests_are_left_alone
}

cases! {
    sides, "sides.txt",
    a_component_loaded_later_still_runs_in_the_browser
    a_module_loaded_later_on_the_server_only_is_fine
    initial_props_also_run_in_the_browser_on_the_next_navigation
    initial_props_that_leave_the_browser_first_are_fine
    other_functions_of_a_page_run_on_the_server
    the_client_instrumentation_file_runs_in_the_browser
    files_that_only_the_server_runs_are_fine
    a_function_of_a_client_module_that_only_server_code_calls_is_fine
    a_function_of_a_client_module_that_both_sides_call_is_reported
    an_assertion_that_the_code_runs_on_the_server_is_a_guard
    html_that_only_the_server_inserts_is_fine
    a_component_without_the_directive_runs_where_its_importer_runs
    an_import_that_only_the_server_functions_of_a_page_use_never_loads_in_the_browser
    an_import_that_the_page_itself_uses_loads_in_the_browser
}

cases! {
    next_config, "next-config.txt",
    a_variable_the_config_reads_for_itself_stays_out_of_the_browser
    the_runtime_settings_of_the_config_are_no_environment
    a_comment_in_the_config_sets_nothing
    a_plugin_that_names_its_variables_leaves_the_others_out
    a_plugin_that_takes_its_names_from_elsewhere_may_set_any
    a_config_that_only_loads_an_env_file_puts_nothing_into_the_browser
    the_dotenv_plugin_of_webpack_may_set_any
    names_of_the_env_setting_reach_the_browser
    an_env_setting_from_a_variable_may_set_any
    a_config_wrapped_by_a_package_is_read_as_written
    a_config_wrapped_by_the_project_itself_may_set_any
}

cases! {
    vite, "vite.txt",
    variables_loaded_for_the_dev_server_stay_out_of_the_browser
    a_variable_that_define_names_is_there
    a_define_with_worked_out_names_may_set_any
    a_prefix_of_its_own_replaces_the_usual_one
    a_prefix_that_is_worked_out_may_allow_any
    public_variables_can_be_read_in_any_way
    a_fallback_does_not_help_a_setting_that_never_arrives
    browser_code_has_no_process
    a_public_name_read_from_process_is_missing_too
    a_process_that_the_project_provides_is_there
    a_server_that_bun_runs_reads_every_variable
    code_that_only_a_vite_server_build_keeps_is_fine
}

cases! {
    other_bundlers, "other-bundlers.txt",
    create_react_app_needs_its_prefix
    code_beside_a_create_react_app_runs_on_a_server
    a_create_react_app_with_a_config_of_its_own_may_set_any
    bundlers_with_rules_of_their_own_are_not_judged
}

cases! {
    realistic, "realistic.txt",
    a_shop_with_an_env_module_a_client_and_server_code
    a_vite_app_with_its_own_server_in_one_package
    an_older_shop_on_the_pages_router
}
