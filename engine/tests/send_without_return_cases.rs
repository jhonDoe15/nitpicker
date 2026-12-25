//! Which refusals `no-send-without-return` reports: a function has given its final answer and still reaches work that
//! was meant for the other requests. `send_without_return/mod.rs` explains the format of the cases.
mod lint_rows;
mod send_without_return;

use send_without_return::findings;

handler_cases! {
    refusals:
    a_wrong_key_still_runs_the_code,
    a_delete_runs_for_someone_who_is_not_allowed,
    a_check_of_what_the_response_carries_is_an_ordinary_condition,
    a_check_of_the_status_so_far_is_an_ordinary_condition,
    a_check_of_a_response_header_is_an_ordinary_condition,
    a_check_that_the_answer_is_still_open_is_left_alone,
    a_check_that_a_fastify_reply_is_still_open_is_left_alone,
    a_refusal_with_write_head,
    a_refusal_written_in_two_statements,
    a_rendered_page_is_an_answer,
    a_redirect_to_the_login_page,
    a_fastify_hook,
    a_nest_handler_that_answers_itself,
    an_answer_that_is_logged_afterwards_is_still_an_answer,
    two_hand_offs_in_one_branch_are_reported_once,
    a_status_alone_is_no_answer,
    one_part_of_a_streamed_answer_is_no_final_answer,
    the_answer_of_a_fetch_is_no_request_to_answer,
    an_accepted_request_goes_on_in_the_background,
    a_named_success_status_goes_on_in_the_background,
    a_success_that_is_answered_again,
    a_cached_answer_that_is_refreshed_afterwards,
}

handler_cases! {
    places:
    a_catch_that_answers_and_lets_the_rest_run,
    a_catch_that_hands_the_error_on_and_lets_the_request_through,
    a_catch_inside_an_outer_branch,
    both_ends_of_a_try_answer_and_a_second_answer_follows,
    an_awaited_catch_callback_leaves_only_the_callback,
    a_return_in_an_awaited_catch_callback_does_not_leave_the_handler,
    a_catch_callback_as_an_expression,
    the_result_of_an_awaited_catch_callback_is_checked,
    a_catch_callback_that_nobody_awaits,
    the_value_that_the_catch_left_missing_is_checked,
    the_value_that_the_catch_left_missing_ends_the_function,
    a_finally_runs_on_purpose,
    the_catch_around_an_answer_is_not_what_runs_next,
    work_after_the_outer_branch,
    an_else_that_does_not_hold_the_rest,
    the_answer_stands_in_the_else,
    an_else_that_holds_the_rest,
    one_bad_item_does_not_stop_the_loop,
    a_break_leaves_the_loop_and_not_the_handler,
    a_break_that_ends_a_switch_at_the_end,
    the_rest_runs_only_after_an_answer,
    work_after_an_answer_that_every_request_gets,
    an_answer_and_what_belongs_to_it_in_the_same_branch,
    a_throw_leaves_the_handler,
    the_process_ends_after_the_answer,
    an_optional_next_step_in_a_catch,
    an_open_answer_in_a_catch,
    another_function_may_have_answered,
}

handler_cases! {
    after:
    only_a_log_line_follows,
    only_the_log_of_the_request_follows,
    only_metrics_follow,
    only_clean_up_follows,
    the_temporary_upload_is_removed,
    a_removed_file_can_be_the_work,
    the_connection_is_dropped,
    a_destroyed_record_is_work,
    the_answer_is_only_closed,
    only_a_value_is_computed,
    a_changed_request_is_work,
    clean_up_does_not_hide_the_work_after_it,
    the_other_branch_cannot_be_the_same_request,
    an_answer_for_every_other_method_follows,
    two_changes_in_one_request_answer_twice,
    the_opposite_condition_holds_the_rest,
    the_opposite_condition_is_part_of_a_longer_one,
    the_opposite_condition_is_a_logical_expression,
    the_same_condition_ends_the_function_later,
    a_condition_that_changed_in_between_holds_nothing_back,
    a_flag_holds_the_rest,
    a_flag_ends_the_function,
    the_open_answer_is_checked_before_the_rest,
    an_unrelated_condition_holds_nothing_back,
    a_function_that_is_only_defined_afterwards,
}

handler_cases! {
    callbacks:
    the_login_page_and_then_the_page_itself,
    a_password_is_hashed_again,
    a_refused_upload_is_accepted,
    a_socket_without_a_token_is_let_in,
    an_inner_callback_hands_the_error_to_the_outer_function,
    an_inner_callback_calls_the_next_step_without_an_error,
    a_visitor_gets_one_value_after_another,
    a_visitor_in_a_loop,
    a_listener_is_called_now_and_registered,
    a_timer_callback_is_called_now_and_repeated,
    an_optional_callback_is_told_first,
    the_answer_is_remembered_and_checked,
    a_text_as_the_error,
}

handler_cases! {
    promises:
    a_rejected_promise_reads_the_missing_result,
    a_rejected_promise_reads_a_member_of_the_missing_result,
    a_rejected_promise_goes_on_with_the_next_step,
    a_rejected_promise_with_other_names,
    a_catch_that_rejects_and_goes_on,
    settling_twice_does_nothing,
    the_result_is_read_with_care,
    the_connection_is_closed_after_a_rejection,
    the_queue_goes_on_after_every_task,
    the_executor_goes_on_after_every_task,
    a_function_named_reject_that_settles_nothing,
}

handler_cases! {
    everyday:
    both_answers_carry_a_status,
    a_download_is_an_answer_too,
    the_success_is_answered_in_the_same_chain,
    the_result_beside_the_error_holds_the_rest,
    the_data_beside_the_error_holds_the_rest,
    the_missing_result_beside_the_error_is_answered_again,
    an_error_is_handed_to_the_callback_and_then_a_result,
    an_awaited_next_comes_back,
    a_failed_command_still_has_its_text,
    a_value_from_outside_the_callback_is_not_missing,
    rejecting_twice_does_nothing,
    the_missing_text_is_parsed,
    a_member_of_the_missing_result_inside_an_object,
    a_success_status_in_a_statement_of_its_own,
    a_success_status_as_an_assignment,
    clean_up_under_its_other_names,
    a_callback_is_called_now_and_kept,
    a_callback_gets_an_error_and_is_used_again,
    neither_part_is_missing,
    one_part_of_two_does_not_rule_the_refusal_out,
    an_empty_list_is_not_a_full_one,
    an_empty_list_written_with_a_not,
    the_caller_learns_whether_it_passed,
    the_answer_itself_passes_the_check,
    the_sign_in_check_got_the_response_first,
}

handler_cases! {
    realistic:
    a_controller_with_good_and_bad_handlers,
    a_server_with_middleware_and_streams,
}

fn places(code: &str) -> Vec<(u64, u64, u64, u64)> {
    let place = |(line, column, end_line, end_column, _)| (line, column, end_line, end_column);
    findings(code).into_iter().map(place).collect()
}

#[test]
fn a_function_with_too_many_ways_is_followed_up_to_a_limit() {
    let refusals: Vec<String> = (0..150)
        .map(|index| format!("if (!req.body.field{index}) {{ res.status(400).json({{}}); }}"))
        .collect();
    let other = "function g(req, res) { if (!ok) { res.status(400).json({}); } save(); }";
    let code = format!("function f(req, res) {{ {} save(); }} {other}", refusals.join(" "));
    assert_eq!(findings(&code).len(), 27);
}

#[test]
fn the_place_is_the_statement_that_answers() {
    let code = "function f(req, res) {
  if (!ok) {
    res.status(400).json({});
    log.warn('no');
  }
  save();
}
";
    assert_eq!(places(code), [(3, 5, 3, 30)]);
}

#[test]
fn the_place_in_a_catch_is_the_statement_that_answers() {
    let code = "async function f(req, res) {
  try {
    await a();
  } catch {
    res.status(500).json({
      error: 1,
    });
  }
  await save();
}
";
    assert_eq!(places(code), [(5, 5, 7, 8)]);
}

#[test]
fn the_place_in_a_short_callback_is_its_expression() {
    let code = "async function f(req, res) {
  await a().catch(() => res.sendStatus(500));
  await save();
}
";
    assert_eq!(places(code), [(2, 25, 2, 44)]);
}

#[test]
fn the_place_in_a_callback_that_returns_is_the_return() {
    let code = "async function f(req, res) {
  await a().catch(() => {
    return res.sendStatus(500);
  });
  await save();
}
";
    assert_eq!(places(code), [(3, 5, 3, 32)]);
}

handler_cases! {
    flags:
    a_flag_remembers_that_the_callback_was_called,
    a_flag_is_switched_in_the_branch_that_answers,
    a_flag_from_the_awaited_catch_ends_the_function,
    a_flag_about_something_else_is_an_ordinary_condition,
}

handler_cases! {
    more_places:
    a_next_step_taken_out_of_an_object,
    an_error_made_by_a_function,
    an_error_made_by_a_method,
    a_result_made_by_a_function,
    an_answer_nobody_waits_for,
    a_method_with_a_computed_name,
    a_status_from_a_variable,
    a_status_without_a_value,
    another_assignment_before_the_answer,
    an_if_that_asks_for_the_callback,
    a_condition_that_hands_the_response_on,
    a_catch_callback_with_a_finally_behind_it,
    a_finally_that_is_not_called,
    the_assigned_result_of_an_awaited_catch_is_checked,
    a_catch_callback_that_gives_something_else_back,
    a_catch_that_does_not_wait_for_the_callback,
    a_catch_at_the_top_of_a_module,
    a_catch_at_the_top_of_a_module_gives_a_value,
    an_answer_in_code_that_never_runs,
    an_answer_that_another_branch_leaves,
    a_flag_beside_an_answer_that_is_given_back,
    a_response_that_is_handed_over_twice,
    a_flag_beside_a_return_without_a_value,
}

handler_cases! {
    conditions:
    the_same_value_is_asked_for_again,
    another_value_is_asked_for,
    a_yes_or_no_is_compared_with_true,
    two_values_are_compared_with_each_other,
    a_number_that_is_too_high,
    a_number_that_is_too_low,
    a_number_against_a_variable,
    a_number_that_may_be_the_limit,
    a_list_with_at_least_one_item,
    a_list_counted_from_the_other_side,
    a_list_that_is_not_empty_from_the_other_side,
    a_sum_is_no_yes_or_no,
    a_value_turned_into_yes_or_no,
    a_yes_or_no_without_a_value,
    a_condition_that_always_holds,
    a_condition_that_never_holds,
    a_condition_that_is_too_long_to_follow,
    a_value_that_the_branch_fills_in,
    a_value_that_the_branch_counts_up,
    the_condition_is_given_back,
    a_fixed_value_is_given_back,
    an_error_in_a_variable_of_its_own,
    an_error_from_outside,
    a_result_taken_apart_beside_the_error,
    a_switch_on_what_the_branch_ruled_out,
    a_switch_on_what_the_branch_found,
    a_switch_that_falls_into_the_next_case,
    many_ways_lead_to_the_answer,
    many_ways_lead_past_the_answer,
    a_value_that_is_compared_with_nothing,
    the_missing_result_is_compared_with_a_value,
    the_missing_result_is_counted,
    the_opposite_of_the_condition_is_given_back,
}

handler_cases! {
    statements:
    a_loop_with_a_name,
    the_rest_after_a_loop_with_a_name,
    a_block_with_a_name,
    a_loop_that_ends_only_with_a_break,
    a_loop_that_never_ends,
    loops_of_every_kind_after_the_answer,
    the_answer_stands_in_a_loop_that_runs_once,
    a_try_with_only_a_finally,
    a_parameter_that_the_try_was_to_set,
    a_function_declared_after_the_answer,
    a_throw_after_the_answer,
    the_work_stands_in_one_arm_of_a_choice,
    the_work_stands_behind_an_and,
    the_work_stands_behind_a_missing_value,
    plain_values_are_no_work,
    a_value_made_of_work,
    an_object_made_for_the_others,
    a_waited_for_value_is_work,
    a_counter_outside_the_handler,
    a_member_of_what_a_call_gives,
    an_item_of_what_a_literal_gives,
    a_member_of_this,
    an_imported_counter,
    a_log_line_that_waits,
    clean_up_of_a_closed_connection,
    something_else_is_destroyed,
    the_uploaded_file_is_removed,
    another_file_is_removed,
    nothing_is_named_for_removal,
    the_answer_is_closed_afterwards,
    a_promise_that_is_settled_with_work,
    a_callback_refuses_inside_a_promise,
    a_loop_without_a_start,
    the_answer_stands_in_a_finally,
    the_work_depends_on_something_else,
    a_query_written_as_a_template,
    a_loop_without_an_end_after_the_answer,
}

handler_cases! {
    real_places:
    a_listener_that_ends_the_wait,
    a_first_message_that_never_came,
    a_client_that_left_early,
    a_member_that_a_listener_switches,
    a_member_that_says_the_object_is_gone,
    a_flag_that_a_loop_switches,
    a_flag_with_the_value_a_listener_gives,
    a_listener_flag_before_a_second_answer,
    a_flag_of_the_whole_module,
    a_flag_in_the_other_arm,
    a_lock_that_is_released,
    a_clean_up_of_its_own,
    a_log_of_another_object,
    a_count_that_picks_the_answer,
    a_second_try_to_answer,
    a_last_part_that_may_not_arrive,
    a_try_that_loads_before_it_answers,
    a_try_with_another_call_before_the_answer,
    the_other_branch_begins_the_response,
    a_response_begun_in_one_branch_and_ended_for_both,
    a_callback_for_every_line,
    a_callback_that_ends_the_loop,
    a_callback_at_the_end_of_a_loop_body,
    a_context_that_knows_whether_it_was_answered,
    a_context_without_a_response,
    a_step_that_ends_without_an_error,
    the_next_handler_without_an_error,
    an_option_to_pass_the_failure_on,
    an_option_to_pass_a_caught_failure_on,
    an_option_beside_an_older_failure,
    an_option_that_does_not_end_the_work,
    a_failure_compared_before_another_try,
    an_error_that_nothing_around_asks_for,
    a_caught_error_that_is_kept_for_later,
    a_caught_error_kept_by_a_catch,
    another_value_that_is_kept_for_later,
    a_client_that_goes_back_to_its_pool,
    a_last_step_beside_another_value,
}

handler_cases! {
    review_places:
    a_client_that_is_closed_for_every_run,
    a_record_that_is_destroyed_is_work,
    nobody_gave_a_callback,
    a_destroyed_response_is_an_answer,
    a_guard_that_is_set_to_null,
    uploads_are_cleaned_for_every_run,
    a_node_red_status_after_done,
    a_loop_over_an_empty_list_does_nothing,
    every_task_of_an_empty_list,
    a_client_that_disconnects_for_every_run,
    a_client_record_that_is_destroyed_with_a_filter,
    a_guard_that_the_condition_does_not_ask,
    a_status_of_something_else,
    a_missing_list_is_not_an_empty_one,
    a_list_that_is_missing_or_empty,
    another_list_than_the_empty_one,
    an_empty_list_that_is_filled_again,
    somebody_gave_a_callback,
}

handler_cases! {
    review_misses:
    a_text_put_together_says_what_failed,
    an_object_with_an_error_code,
    the_error_is_the_answer,
    a_request_without_a_token_goes_on_twice,
    a_server_that_is_not_ready_still_saves,
    a_message_to_a_closed_socket,
    a_plain_done_of_a_node_stays_silent,
    a_kind_of_failure_is_no_option,
    an_exception_by_a_short_name,
    an_object_without_an_error,
    another_answer_with_a_status,
    an_option_that_is_no_part_of_the_failure,
    a_number_put_together,
    the_client_may_have_left,
    an_error_object_made_from_another,
    a_kind_of_failure_that_is_set_later,
    a_list_that_is_read_again,
}

handler_cases! {
    review_small:
    a_member_that_is_switched_after_the_branch,
    another_member_than_the_one_asked_for,
    a_member_of_the_refused_request,
    listeners_are_removed_for_every_run,
    a_file_is_closed_for_every_run,
    an_answer_through_a_promise_or_a_callback,
    another_object_that_rejects,
    an_error_and_a_callback_in_one_condition,
    two_checks_of_the_callback,
    the_other_arm_of_an_error_and_a_callback,
    a_guarded_call_as_a_statement,
    a_guarded_call_of_every_run,
    a_call_with_a_reason_of_its_own,
}
