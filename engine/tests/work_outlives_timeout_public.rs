//! Code from public projects that `work-outlives-timeout` once read wrongly, each beside a form that it reports.
mod work_outlives_timeout;

use work_outlives_timeout::{assert_all_tested, assert_case};

const SILENT: &str = include_str!("work_outlives_timeout/public/silent.txt");
const HARMLESS: &str = include_str!("work_outlives_timeout/public/harmless.txt");
const STOPPED: &str = include_str!("work_outlives_timeout/public/stopped.txt");
const REPORTED: &str = include_str!("work_outlives_timeout/public/reported.txt");

macro_rules! cases {
    ($file:ident, $cases:ident, $($name:ident)*) => {
        mod $file {
            use super::*;

            $(#[test]
            fn $name() {
                assert_case($cases, stringify!($name));
            })*

            #[test]
            fn every_case_of_the_file_has_a_test() {
                assert_all_tested($cases, &[$(stringify!($name)),*]);
            }
        }
    };
}

cases! {
    silent, SILENT,
    the_caller_closes_the_transport_it_handed_in
    a_function_of_the_project_closes_the_transport
    a_function_that_calls_itself_for_the_next_round
    a_ping_whose_connection_goes_back
    one_model_answer_that_is_asked_for_again
    model_answers_that_each_have_their_own_limit
    a_transaction_whose_own_limit_is_not_shown
    the_error_that_is_tried_again_is_another_one
    another_package_of_the_project_ends_the_process
    only_a_named_error_of_the_answer_is_tried_again
    work_that_the_route_starts_and_never_waits_for
    a_ping_that_also_asks_for_the_time
    a_lock_that_only_a_shutdown_waits_for
}

cases! {
    harmless, HARMLESS,
    an_account_whose_address_can_only_exist_once
    a_model_that_the_next_one_only_replaces_on_a_failure
    the_error_is_kept_and_then_tested
    a_run_that_is_told_to_stop
    a_client_that_a_list_of_the_service_keeps
    the_server_ends_the_query_first
    the_rollback_waits_for_the_only_query
    a_health_check_reads_the_state_of_the_server
    a_client_that_the_process_keeps
    an_answer_that_comes_late_is_still_used
    a_client_that_is_closed_after_the_error_was_kept
    a_rollback_that_waits_for_the_commit
    a_second_try_that_first_looks_for_the_customer
    the_only_caller_is_a_test_with_another_name
    a_function_with_a_longer_name_closes_the_client
    an_inner_function_closes_all
    a_model_that_answers_for_one_of_the_keys
    answers_that_are_stored_for_the_next_reader
    the_answer_says_that_the_work_goes_on
    the_function_that_lends_the_manager_is_judged_itself
    a_log_line_that_is_written_again
}

cases! {
    stopped, STOPPED,
    the_work_gets_the_signal_that_the_timer_aborts
    the_helper_hands_a_signal_to_the_work
    the_work_reads_a_signal_from_the_code_around_it
    the_work_checks_a_flag_that_the_timeout_sets
    the_timeout_ends_the_process
    the_result_of_the_late_work_is_taken_care_of
    the_helper_calls_back_to_stop_the_work
    p_timeout_cancels_work_that_can_be_cancelled
}

cases! {
    reported, REPORTED,
    a_transport_that_nobody_closes
    a_function_that_calls_itself_with_the_same_mail
    a_transaction_that_may_run_longer_than_the_wait
    a_very_long_call_is_shortened
    a_loop_of_model_calls_that_answers_tools
    two_tries_at_once_after_a_lookup
    a_client_that_is_only_closed_once_it_was_connected
    a_helper_of_another_package_of_the_project
}
