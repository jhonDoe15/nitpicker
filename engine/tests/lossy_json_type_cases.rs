//! Which types of JSON values `lossy-json-type` reports. Each test is a case of a file in `lossy_json`.
mod lossy_json;

macro_rules! cases {
    ($file:ident, $path:literal, $($name:ident)*) => {
        mod $file {
            const CASES: &str = include_str!(concat!("lossy_json/", $path));

            $(#[test]
            fn $name() {
                crate::lossy_json::assert_case(CASES, stringify!($name));
            })*

            #[test]
            fn every_case_of_the_file_has_a_test() {
                crate::lossy_json::assert_all_tested(CASES, &[$(stringify!($name)),*]);
            }
        }
    };
}

cases! {
    reads, "cases/reads.txt",
    a_variable_that_gets_the_value_later
    a_variable_that_starts_empty_and_gets_the_value_in_a_try
    a_field_of_a_class_gets_the_value
    a_typed_parameter_of_the_next_step_gets_the_value
    a_cast_in_the_next_step
    a_state_setter_gets_the_value_without_a_cast
    a_state_setter_is_the_next_step
    a_state_without_a_written_type_says_nothing
    a_state_that_gets_converted_rows_is_fine
    a_state_that_starts_from_storage
    a_function_of_the_project_takes_the_value_as_its_typed_parameter
    a_function_of_the_project_that_converts_its_parameter_is_fine
    rows_flattened_through_json_for_the_props_of_a_page
    the_props_of_a_page_that_says_what_json_holds
    a_row_flattened_through_json_for_a_client_component
    a_choice_between_the_value_and_nothing
    a_double_cast_is_one_finding
    text_from_a_worker_or_a_file_is_json_too
    a_message_of_a_worker_is_no_json
    a_copy_made_with_structured_clone_keeps_its_dates
    a_state_whose_date_is_converted_where_it_is_shown_is_fine
    a_client_component_that_converts_where_it_shows_is_fine
    a_page_that_converts_or_never_reads_the_date_is_fine
}

cases! {
    wrappers, "cases/wrappers.txt",
    an_own_generic_function_that_returns_json
    an_own_generic_function_that_casts_to_its_parameter
    an_own_generic_function_whose_type_comes_from_the_place_it_is_used
    a_method_that_hands_its_type_to_another_one
    a_function_that_returns_json_under_a_name
    the_status_beside_the_json_is_all_that_is_read
    an_envelope_around_the_type_parameter
    a_storage_helper
    a_type_that_json_holds_goes_through_the_wrapper
    a_wrapper_with_a_reviver_is_fine
    a_wrapper_that_checks_with_a_schema_is_fine
    a_wrapper_that_the_caller_gives_a_converter_is_fine
    a_result_of_a_wrapper_that_is_converted_is_fine
    a_generic_function_that_reads_no_json_is_fine
    a_client_of_a_package_we_cannot_read_is_fine
    axios_gives_its_data_the_type
    an_own_axios_instance
    an_axios_instance_that_transforms_is_fine
    an_axios_instance_with_a_converting_interceptor_is_fine
    an_interceptor_on_the_shared_axios_in_another_file_is_fine
    an_interceptor_from_a_package_may_convert
    an_interceptor_that_only_handles_errors_converts_nothing
    ky_got_and_ofetch_take_a_type
    ky_got_and_ofetch_with_their_own_parser_are_fine
    a_query_hook_gives_the_answer_its_type
    a_query_hook_whose_function_converts_or_selects_is_fine
    a_query_hook_without_a_fetcher_in_sight_is_fine
    a_type_that_was_wrong_before_the_hook_is_one_finding
    a_hook_whose_date_is_converted_where_it_is_shown_is_fine
    an_answer_of_bytes_is_no_json
    the_next_step_after_a_wrapper_or_a_client_converts
    a_wrapper_that_walks_the_answer_and_makes_dates_is_fine
    clients_that_get_their_converter_later_or_for_one_call_are_fine
    a_cycle_of_imports_ends
    a_base_type_that_is_an_index_signature
    every_call_of_a_function_is_followed
    a_converting_client_under_another_name
    a_method_of_an_object_literal_reads_the_value
    database_clients_however_they_are_made
    a_guard_or_a_loop_over_the_values_converts
    an_instance_or_a_reviver_handed_in_converts
    a_converting_hook_or_select_is_fine
}

cases! {
    types, "cases/types.txt",
    a_generic_type_with_its_argument
    a_generic_type_that_drops_or_holds_plain_values_is_fine
    a_generic_type_from_a_package_is_unknown
    picked_and_omitted_members
    picked_members_behind_a_name_or_a_computed_key_are_unknown
    a_member_type_taken_out_of_another_type
    a_namespace_and_a_default_import
    index_signatures_and_tuples
    a_mapped_type_that_turns_dates_into_text_is_fine
    other_types_that_json_cannot_hold
    a_big_number_that_may_also_be_text_or_a_number_is_fine
    functions_errors_files_and_missing_values_are_left_alone
    a_type_of_the_project_with_a_built_in_name_is_fine
    a_type_alias_for_a_date
}

cases! {
    models, "cases/models.txt",
    a_prisma_model_with_a_date
    a_prisma_model_with_relations_added
    other_prisma_columns_that_json_changes
    a_prisma_model_without_dates_and_one_without_a_schema_are_fine
    a_drizzle_row_with_a_date
    a_drizzle_row_that_keeps_dates_as_text_is_fine
    the_type_of_a_schema_that_was_never_run
    the_type_of_a_schema_that_was_run_or_holds_text_is_fine
    the_fields_of_a_class_also_with_decorators
    a_class_that_is_built_from_the_value_is_fine
    private_and_static_fields_and_getters_are_no_members_of_the_value
    a_method_of_a_class_is_called_on_the_value
    a_class_that_only_shapes_the_value_is_fine
    columns_and_schemas_that_only_look_like_lost_types_are_fine
}

cases! {
    converted, "cases/converted.txt",
    a_reviver_that_makes_nothing
    a_reviver_that_only_makes_dates_leaves_the_set_lost
    revivers_that_make_or_may_make_dates_are_fine
    superjson_and_devalue_bring_dates_back
    superjson_for_another_value_of_the_file_changes_nothing
    one_of_two_values_is_converted
    a_setting_with_the_name_of_the_member_converts_nothing
    a_new_date_of_something_else_converts_nothing
    a_schema_that_checks_something_else_converts_nothing
    a_helper_that_only_gets_another_member_converts_nothing
    the_result_of_the_schema_is_thrown_away
    a_set_made_of_a_copied_set_throws
    a_set_that_was_written_as_a_list_is_fine
    a_replacer_that_the_reader_undoes_is_fine
    only_one_member_of_a_nested_value_is_converted
    two_members_of_the_same_name_and_one_is_converted
    a_member_put_back_with_assign_and_a_big_number_made_again_are_fine
    a_member_converted_through_a_date_library_is_fine
    a_member_converted_only_on_one_way_out
    an_early_way_out_without_a_date_is_fine
}

cases! {
    uses, "cases/uses.txt",
    a_date_method_is_called_on_a_value_that_stays_here
    dates_are_subtracted_or_compared_with_now
    a_set_is_asked_or_measured
    the_date_itself_goes_on
    the_value_goes_on_into_a_store_or_a_callback
    nobody_reads_the_date_of_a_value_that_stays_here
    nobody_reads_the_date_of_rows_that_stay_here
    the_date_is_only_shown_as_text_or_asked_for
    two_dates_of_the_value_compared_with_each_other_are_fine
    the_value_only_goes_back_into_json
    prisma_and_mongoose_take_a_date_as_text
    drizzle_calls_a_method_of_the_date
    every_caller_of_a_function_of_this_file_converts
    one_caller_of_a_function_of_this_file_does_not_convert
    an_exported_function_is_reported_although_a_caller_converts
    tests_stories_and_mocks_are_left_alone
    a_list_under_the_type_of_a_set_can_be_walked
    a_private_method_whose_callers_convert_or_read_something_else_is_fine
    the_database_client_comes_from_another_file
    a_typeorm_repository_takes_a_date_as_text
    the_value_is_sent_on_as_json_or_logged
    the_value_goes_to_a_function_that_never_needs_the_date
    a_date_library_takes_the_text
    other_kinds_are_used_in_a_way_that_text_allows
}

cases! {
    realistic, "realistic.txt",
    a_dashboard_with_a_client_a_store_and_a_page
    a_server_that_reads_requests_caches_and_settings
    a_settings_store_with_a_set_a_map_and_copies
}
