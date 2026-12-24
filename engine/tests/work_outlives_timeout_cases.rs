//! Which work `work-outlives-timeout` reports. Each test is a case of a file in `work_outlives_timeout`.
mod work_outlives_timeout;

macro_rules! cases {
    ($file:ident, $path:literal, $($name:ident)*) => {
        mod $file {
            const CASES: &str = include_str!(concat!("work_outlives_timeout/", $path));

            $(#[test]
            fn $name() {
                crate::work_outlives_timeout::assert_case(CASES, stringify!($name));
            })*

            #[test]
            fn every_case_of_the_file_has_a_test() {
                crate::work_outlives_timeout::assert_all_tested(CASES, &[$(stringify!($name)),*]);
            }
        }
    };
}

cases! {
    giving_up, "reported/giving_up.txt",
    a_race_against_a_timer_that_throws
    a_race_against_a_timer_that_returns_a_marker
    a_race_against_the_timer_of_node
    a_race_whose_arms_are_listed_first
    the_package_p_timeout_only_stops_waiting
    a_promise_written_by_hand_that_settles_on_a_timer
    a_helper_of_another_file_is_reported_where_the_work_starts
    a_helper_that_starts_the_work_itself
    a_helper_method_of_the_same_class
    a_helper_behind_a_path_alias_and_an_index_file
    a_helper_that_calls_another_helper
    plain_javascript_with_require
}

cases! {
    done_twice, "reported/done_twice.txt",
    a_mail_is_sent_again_on_each_try
    a_customer_is_charged_again_on_each_try
    a_row_is_inserted_again_on_each_try
    a_job_is_queued_again_and_a_counter_goes_up_again
    the_caller_in_another_file_tries_again
    a_retry_package_tries_again
    the_timeout_becomes_an_answer_that_the_caller_tries_again
    the_same_mail_goes_out_through_a_second_provider
    a_key_that_is_new_on_each_try_protects_nothing
    a_helper_that_tries_again_under_another_name
}

cases! {
    writes_later, "reported/writes_later.txt",
    a_route_answers_that_it_failed_and_the_import_goes_on
    the_write_is_two_calls_away_in_another_file
    work_written_in_place_is_reported_at_its_first_late_write
    a_prisma_transaction_may_run_longer_than_the_wait
    a_drizzle_transaction_has_no_limit_of_its_own_and_commits_later
    an_injected_service_does_the_writes
    the_failure_is_returned_instead_of_thrown
    the_order_is_marked_as_failed_and_then_paid
    a_signal_that_the_work_never_gets
    a_signal_that_the_work_never_looks_at
    the_first_write_has_started_and_the_next_one_is_late
    a_failure_that_is_logged_and_passed_on
    a_signal_that_nobody_aborts
    a_signal_that_comes_long_after_the_timeout
    one_of_two_callers_passes_the_failure_on
}

cases! {
    taken_away, "reported/taken_away.txt",
    a_rollback_while_the_transaction_still_writes
    a_connection_goes_back_to_the_pool_while_its_query_runs
    a_function_that_lends_a_connection_takes_it_back_on_a_timeout
    a_query_runner_is_rolled_back_and_released
    the_transaction_function_of_typeorm_and_drizzle_rolls_back_under_the_work
    a_lock_is_free_while_the_work_under_it_goes_on
    a_shared_lock_in_redis_is_free_while_the_work_goes_on
    a_lock_helper_frees_the_lock_whatever_work_it_was_given
    the_database_stops_the_query_long_after_the_wait
}

cases! {
    never_given_back, "reported/never_given_back.txt",
    a_late_connection_never_returns_to_the_pool
    a_mysql_pool_has_no_limit_for_waiting
    a_late_lock_is_held_by_nobody
    a_new_client_goes_on_connecting
    a_tool_server_that_is_started_and_forgotten
    the_pool_waits_longer_than_the_code_does
}

cases! {
    goes_on_paying, "reported/goes_on_paying.txt",
    a_loop_of_model_calls
    one_call_that_runs_many_steps_with_tools
    an_agent_that_takes_several_steps_by_default
}

cases! {
    stopped, "silent/stopped.txt",
    the_work_gets_the_signal_that_the_timer_aborts
    the_helper_hands_a_signal_to_the_work
    the_work_has_a_signal_with_its_own_time_limit
    the_work_reads_a_signal_from_the_code_around_it
    the_work_checks_a_flag_that_the_timeout_sets
    the_timeout_closes_what_the_work_runs_on
    the_timeout_ends_the_process
    the_work_is_waited_for_before_anything_else_happens
    the_result_of_the_late_work_is_taken_care_of
    the_transaction_ends_before_the_wait_does
    a_child_process_is_killed_on_the_timeout
    several_model_steps_that_can_be_stopped
    the_helper_calls_back_to_stop_the_work
    p_timeout_cancels_work_that_can_be_cancelled
}

cases! {
    may_happen_again, "silent/may_happen_again.txt",
    a_key_makes_the_second_try_harmless
    a_write_that_ends_the_same_however_often_it_runs
    reading_again_is_harmless
    a_single_write_without_another_try
    each_turn_of_the_loop_sends_another_mail
    a_timeout_is_not_tried_again
    the_second_provider_gets_another_message
    each_turn_of_a_counting_loop_sends_another_mail
    a_function_named_retry_that_runs_once
    one_late_write_that_ends_the_same_however_often_it_runs
}

cases! {
    may_go_on, "silent/may_go_on.txt",
    health_checks_and_other_reads
    a_best_effort_notice_whose_timeout_is_only_logged
    the_user_is_told_that_the_work_goes_on
    the_last_writes_of_a_server_that_shuts_down
    only_a_cache_or_a_log_is_written_late
    all_writes_have_started_before_the_wait
    single_model_calls
    code_in_a_test_file
    every_caller_only_logs_the_timeout
}

cases! {
    given_back, "silent/given_back.txt",
    the_connection_is_destroyed_instead_of_returned
    the_database_stops_the_query_before_the_wait_ends
    a_transaction_that_refuses_late_queries
    a_late_connection_is_handed_back
    the_pool_itself_stops_waiting
    the_lock_package_has_its_own_timeout
    the_wait_is_around_the_lock_and_not_under_it
    a_lock_around_a_read
    the_lock_is_kept_until_the_work_has_ended
    the_new_client_is_closed_when_it_is_late
    a_shared_client_may_go_on_connecting
    a_limit_on_how_much_runs_at_once_is_no_lock
    a_temporary_folder_that_is_gone_only_stops_the_work
}

cases! {
    not_sure, "silent/not_sure.txt",
    a_helper_of_a_package_whose_behaviour_is_not_shown
    a_helper_with_the_name_that_does_no_race
    a_race_without_a_timer
    work_of_a_package_or_of_the_caller
    a_method_with_the_name_of_a_write_on_something_else
    a_post_whose_effect_is_not_shown
    a_pool_whose_settings_are_not_shown
    a_failure_that_becomes_a_default_value
    a_job_whose_tries_are_not_shown
    files_written_late
    a_signal_that_is_only_looked_at_before_the_first_write
    the_time_limit_of_a_whole_request
    work_of_a_package_under_a_lock
    a_pool_whose_settings_are_only_partly_shown
    limits_whose_length_is_not_shown
    a_failure_that_becomes_null
}

cases! {
    shop, "realistic/shop.txt",
    a_shop_mixes_work_that_may_and_may_not_go_on
}

cases! {
    importer, "realistic/importer.txt",
    an_importer_mixes_connections_locks_and_signals
}

cases! {
    assistant, "realistic/assistant.txt",
    an_assistant_mixes_models_tools_and_storage
}
