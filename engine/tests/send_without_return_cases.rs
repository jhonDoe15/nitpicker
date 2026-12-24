//! Which refusals `no-send-without-return` reports: a function has given its final answer and still reaches work that
//! was meant for the other requests. `send_without_return/mod.rs` explains the format of the cases.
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
