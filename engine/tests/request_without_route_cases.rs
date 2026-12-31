//! Which requests `request-without-route` reports. Each test is a case of a file in `request_without_route`.
mod request_without_route;

macro_rules! cases {
    ($file:ident, $path:literal, $is_silent:literal, $($name:ident)*) => {
        mod $file {
            const CASES: &str = include_str!(concat!("request_without_route/", $path));

            $(#[test]
            fn $name() {
                crate::request_without_route::assert_case(CASES, stringify!($name));
            })*

            #[test]
            fn every_case_of_the_file_has_a_test() {
                crate::request_without_route::assert_all_tested(CASES, &[$(stringify!($name)),*], $is_silent);
            }
        }
    };
}

cases! {
    reported_methods, "reported/methods.txt", false,
    a_method_that_the_route_file_does_not_export
    a_request_without_a_method_is_a_get
    a_fixed_path_that_only_the_dynamic_route_takes
    a_fixed_route_wins_over_the_dynamic_one_that_has_the_method
    one_branch_of_the_method_is_not_accepted
    the_method_that_belongs_to_the_address_of_the_same_condition
    a_record_id_never_means_the_fixed_route_beside_it
    a_longer_route_does_not_help_a_record_id
    patch_in_lower_case_is_another_method
    a_type_a_comment_or_a_lower_case_export_is_no_handler
    a_handler_exported_as_default_answers_nothing_in_a_route_file
    handlers_exported_again_under_other_names_count_by_their_new_name
    everything_exported_again_from_a_module_that_can_be_read
    a_catch_all_route_with_the_wrong_handlers
    a_page_handler_that_lets_only_some_methods_in
    a_page_handler_that_refuses_every_other_method_at_its_end
    a_route_in_a_folder_that_looks_like_build_output_or_a_test
}

cases! {
    reported_missing, "reported/missing.txt", false,
    an_address_that_no_file_serves
    the_method_does_not_have_to_be_known
    an_address_one_folder_too_short_or_too_long
    a_record_below_a_route_that_has_none
    a_catch_all_needs_at_least_one_segment
    another_case_is_another_address
    a_private_folder_serves_nothing
    the_names_of_groups_and_slots_are_not_in_the_address
    a_file_beside_the_route_is_no_route
    a_route_that_was_commented_out_or_written_as_mjs
    a_file_of_the_pages_folder_without_the_pages_ending
    a_failure_that_the_code_swallows_still_never_works
    both_addresses_of_a_condition_are_requested
    an_address_outside_api_beside_routes_of_its_own
    rules_of_the_config_that_do_not_cover_the_address
    a_middleware_that_only_lets_through_or_refuses
    a_middleware_that_rewrites_only_pages
    vercel_settings_that_send_nothing_elsewhere
    a_middleware_of_a_known_sign_in_package
    a_middleware_that_refreshes_the_session_in_a_file_of_the_project
    pages_with_values_that_do_not_fit_the_address
}

cases! {
    reported_requests, "reported/requests.txt", false,
    the_address_put_together_in_other_ways
    an_address_object_of_the_same_site
    a_query_glued_to_the_address
    addresses_kept_in_another_module
    axios_in_each_of_its_forms
    an_axios_client_with_an_address_of_this_site
    a_beacon_is_a_post_and_an_event_source_a_get
    a_request_in_server_code_or_plain_javascript
}

cases! {
    reported_helpers, "reported/helpers.txt", false,
    a_helper_that_hands_the_address_on
    a_helper_that_puts_a_folder_in_front
    the_method_in_the_options_that_a_helper_hands_on
    the_fetcher_of_swr_gets_the_key_as_its_address
    the_helpers_that_hand_on_everything_or_have_a_usual_method
}

cases! {
    silent_routes, "silent/routes.txt", true,
    every_way_to_name_a_folder
    every_kind_of_page_handler_file
    routes_in_the_app_and_the_pages_folder_side_by_side
    a_route_further_on_that_the_fixed_one_does_not_hide
    endings_that_the_config_sets
    a_page_or_a_public_file_at_the_address
    images_that_next_makes_from_other_files
    functions_that_vercel_serves_beside_the_app
    a_base_path_that_the_address_carries
    an_address_without_the_base_path_may_belong_to_another_app
    a_base_path_that_is_worked_out
    a_page_with_values_in_its_address_answers_too
    a_page_for_every_other_address_answers_too
    routes_in_folders_that_look_like_build_output_or_tests
}

cases! {
    silent_handlers, "silent/handlers.txt", true,
    handlers_exported_in_every_usual_way
    everything_exported_again_from_a_module_that_cannot_be_read
    head_comes_with_get_and_options_with_every_route
    a_method_in_lower_case_that_fetch_corrects
    a_page_handler_that_takes_every_method_or_does_not_say
    a_page_handler_whose_refusal_depends_on_more_than_the_method
    a_page_handler_that_lets_the_method_in
    a_page_handler_that_answers_a_method_before_it_refuses_the_rest
}

cases! {
    silent_elsewhere, "silent/elsewhere.txt", true,
    rewrites_send_the_address_to_another_server
    rewrites_come_before_a_dynamic_route
    a_redirect_answers_an_old_address
    rewrites_that_the_config_does_not_show
    rewrites_with_an_address_that_is_worked_out
    a_config_that_another_file_of_the_project_builds
    the_hosting_settings_send_the_address_elsewhere
    a_middleware_that_rewrites_addresses_of_the_api
    a_middleware_that_answers_the_address_itself
    an_app_without_an_api_of_its_own_uses_another_server
    a_server_in_the_same_package
    a_server_in_another_package_of_the_repository
    a_route_of_another_next_app_of_the_repository
    a_shared_package_does_not_say_which_app_it_runs_in
    a_static_export_has_no_server_of_its_own
    a_mock_server_answers_in_the_browser
    a_project_without_next
    a_fixed_route_that_a_rewrite_also_covers_is_left_alone
    a_hono_server_in_the_same_package
    a_plain_node_server_in_the_same_package
    a_static_export_that_only_some_builds_make
    a_middleware_of_a_package_that_rewrites_or_is_not_known
}

cases! {
    silent_unclear, "silent/unclear.txt", true,
    another_server_or_one_that_cannot_be_told
    an_address_that_starts_with_a_value
    a_value_that_may_name_a_fixed_route
    a_value_that_may_hold_several_segments
    a_method_that_is_worked_out
    an_address_that_changes_on_the_way
    method_and_address_that_belong_together
    a_fetch_that_is_not_the_one_of_the_browser
    a_fetch_that_the_app_replaces
    an_axios_that_sends_its_requests_elsewhere
    a_helper_that_changes_what_it_is_given
    a_key_of_swr_without_a_fetcher_that_can_be_read
    text_that_is_no_request
    code_that_only_tests_or_stories_run
    files_of_the_app_that_are_no_api
    a_name_that_ends_in_id_may_still_name_one_of_the_fixed_routes
    a_value_glued_to_another_value_or_to_a_name
    a_condition_inside_the_address_that_the_method_shares
    a_helper_that_chooses_the_method_by_what_it_gets
    a_client_of_the_project_that_is_called_axios
}

cases! {
    documents, "realistic/documents.txt", false,
    a_document_app_on_the_app_router
}

cases! {
    shop, "realistic/shop.txt", false,
    an_older_shop_on_the_pages_router
}

cases! {
    workspace, "realistic/workspace.txt", false,
    a_repository_with_two_next_apps_and_a_package
}
