//! What `stale-prop-copy` reports. Each test is a case of a file in `stale_copy/cases`.
mod stale_copy;

macro_rules! cases {
    ($file:ident, $path:literal, $($name:ident)*) => {
        mod $file {
            const CASES: &str = include_str!(concat!("stale_copy/cases/", $path));

            $(#[test]
            fn $name() {
                crate::stale_copy::assert_case(CASES, stringify!($name));
            })*

            #[test]
            fn every_case_of_the_file_has_a_test() {
                crate::stale_copy::assert_all_tested(CASES, &[$(stringify!($name)),*]);
            }
        }
    };
}

cases! {
    copies, "copies.txt",
    a_helper_that_fills_the_copy_for_a_pick_is_fine
    a_hook_that_returns_a_pair_or_the_form_itself_keeps_it
    a_component_that_sets_what_a_hook_gave_it_follows_the_prop
    a_text_built_from_the_prop_is_a_copy
    a_method_of_the_prop_gives_a_copy
    a_starting_function_with_a_body_gives_a_copy
    a_helper_that_builds_the_draft_keeps_it
    a_variable_or_memo_between_the_prop_and_the_state_changes_nothing
    a_reducer_that_starts_with_the_prop_keeps_it
    a_reducer_that_gets_the_new_prop_follows_it
    a_hook_of_the_project_that_copies_what_it_is_given_keeps_it
    a_hook_of_the_project_that_follows_what_it_is_given_is_fine
    a_hook_that_cannot_be_read_may_follow_the_prop
    an_effect_that_runs_once_does_not_follow_the_prop
    an_effect_that_copies_when_the_form_opens_or_the_id_changes_follows_it
    one_field_that_is_forgotten_in_the_effect_is_still_kept
    a_form_that_is_emptied_after_saving_does_not_follow_the_prop
    a_prop_named_initial_or_default_is_kept_too_when_the_parent_picks_another_record
    a_plain_value_that_every_keystroke_hands_back_is_not_judged
    a_value_that_the_child_itself_hands_back_is_no_other_record
    a_ref_that_remembers_the_last_prop_is_no_copy
    a_draft_that_is_kept_for_each_record_is_fine
    a_form_that_hands_back_the_saved_record_still_keeps_the_first_pick
    a_flag_worked_out_from_the_record_holds_nothing_of_it
}

cases! {
    keys, "keys.txt",
    a_component_reached_deep_down_first_is_still_read_later
    a_choice_of_fixed_keys_in_a_variable_renews_nothing
    a_key_that_never_changes_renews_nothing
    a_key_that_follows_the_record_renews_the_form
    a_key_that_the_parent_counts_up_renews_the_form
    a_key_that_only_tells_new_from_edit_stays_the_same_between_two_records
    a_key_that_tells_new_from_edit_is_enough_for_a_dialog_that_closes_in_between
    a_key_that_changes_whenever_the_dialog_opens_is_fine
    a_key_inside_the_child_renews_what_is_in_it
    the_same_form_on_both_sides_of_a_choice_is_one_form
    another_component_or_key_on_the_other_side_of_a_choice_makes_a_new_form
    the_same_form_in_two_returns_is_one_form
    a_form_drawn_by_a_component_made_while_rendering_is_always_new
    a_list_that_draws_one_form_for_each_record_is_fine
}

cases! {
    dialogs, "dialogs.txt",
    conditions_that_name_each_other_do_not_hang
    a_form_shown_for_a_flag_or_a_pick_stays
    a_dialog_that_is_always_there_keeps_the_first_record_while_closed
    a_dialog_that_draws_nothing_while_closed_still_keeps_its_state
    a_dialog_that_copies_the_record_when_it_opens_is_fine
    a_form_inside_a_dialog_that_drops_its_content_is_made_again
    a_dialog_that_is_told_to_keep_its_content_keeps_the_first_record
    an_ant_design_modal_or_drawer_keeps_its_content_unless_told_to_drop_it
    a_modal_of_the_project_itself_is_not_the_one_of_ant_design
    a_form_beside_the_list_that_another_state_opened_stays_for_the_next_record
    a_form_that_the_next_pick_closes_first_is_fine
    a_dialog_over_the_page_that_another_state_opened_closes_before_the_next_pick
}

cases! {
    picks, "picks.txt",
    rows_listed_only_while_nothing_is_picked_cannot_pick_again
    a_component_in_between_hands_the_record_on
    a_component_in_between_that_may_take_the_form_away_is_fine
    rows_of_a_table_pick_through_its_columns
    rows_of_a_table_pick_through_the_callbacks_it_is_given
    a_saved_or_refreshed_record_is_the_same_one
    the_next_or_previous_record_is_another_one
    a_step_of_the_state_that_never_reaches_the_child_is_fine
    a_record_from_the_address_or_a_store_is_not_judged
    a_copy_beside_the_picked_record_in_the_same_component_is_kept
    a_copy_that_every_pick_sets_as_well_is_fine
    a_copy_that_only_some_picks_set_is_not_judged
    a_copy_that_follows_later_is_fine
    a_draft_that_is_filled_when_editing_starts_is_fine
    a_draft_that_is_saved_into_the_state_it_came_from_is_fine
    the_same_record_looked_up_again_is_no_other_pick
    a_form_that_goes_away_while_the_next_record_loads_is_fine
    a_record_that_a_query_loads_for_the_picked_id_is_not_judged
    callbacks_given_to_a_hook_that_cannot_be_read_are_not_judged
}

cases! {
    libraries, "libraries.txt",
    a_reset_with_values_built_from_the_record_follows_it
    default_values_of_react_hook_form_are_read_once
    a_reset_to_the_defaults_after_saving_does_not_follow_the_prop
    react_hook_form_follows_its_values
    a_form_that_is_reset_with_the_new_record_is_fine
    a_form_whose_fields_are_set_from_the_new_record_is_fine
    formik_reads_its_initial_values_once
    the_form_of_mantine_reads_its_initial_values_once
    the_form_of_ant_design_reads_its_initial_values_once
    forms_that_take_over_new_initial_values_by_themselves_are_fine
    a_form_hook_that_is_not_known_may_follow_the_prop
    an_input_reads_its_default_value_once
    a_select_box_or_component_of_a_package_does_so_too
    an_input_with_a_key_of_its_own_is_made_again
    inputs_inside_a_dialog_are_made_again_when_it_opens
    a_form_hook_outside_the_dialog_that_shows_it_is_kept
    a_form_or_input_beside_the_list_keeps_the_first_pick
    a_form_that_every_pick_resets_is_fine
    an_input_that_reports_what_is_typed_to_its_own_state_is_not_judged
    a_default_value_that_is_no_field_of_a_form_is_not_judged
    inputs_beside_the_list_that_something_around_them_renews_are_fine
    a_reset_without_the_record_only_follows_in_ant_design
    every_library_has_a_call_that_sets_the_new_values
    a_form_of_ant_design_that_every_pick_fills_is_fine
    a_form_of_ant_design_with_a_store_of_its_own_beside_it_keeps_the_first_pick
}

cases! {
    realistic, "realistic.txt",
    a_settings_page_with_a_form_above_its_table
    a_file_list_with_one_dialog_for_every_action
    a_customer_page_with_details_notes_and_filters
}
