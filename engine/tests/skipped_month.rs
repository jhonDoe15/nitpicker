//! What `skipped-month` reports and leaves alone. `« »` in a case marks the expression it reports; a case without
//! marks is silent.
mod marked_cases;

const COMMAND: &str = "skipped-month";

macro_rules! cases {
    ($name:ident, $file:literal) => {
        #[test]
        fn $name() {
            let text = include_str!(concat!("skipped_month/", $file, ".txt"));
            marked_cases::assert_cases(COMMAND, stringify!($name), text);
        }
    };
}

cases!(
    a_month_counted_from_today_is_reported_where_the_month_is_read,
    "reported/months"
);
cases!(a_day_that_is_set_after_the_month_is_reported, "reported/day-set-after");
cases!(an_end_of_month_counted_from_any_day_is_reported, "reported/month-end");
cases!(
    a_calendar_that_starts_today_and_moves_by_months_is_reported,
    "reported/views"
);
cases!(a_date_that_somebody_pays_or_acts_on_is_reported, "reported/due-dates");
cases!(a_helper_that_adds_months_to_any_date_is_reported, "reported/helpers");

cases!(a_date_on_a_day_that_every_month_has_is_silent, "silent/day-first");
cases!(a_date_that_is_corrected_is_silent, "silent/corrected");
cases!(a_rough_limit_is_silent, "silent/rough");
cases!(a_step_that_meets_no_shorter_month_is_silent, "silent/no-short-month");
cases!(code_that_does_not_show_enough_is_silent, "silent/unclear");
cases!(callers_and_tests_are_taken_into_account, "silent/elsewhere");

cases!(
    right_and_wrong_dates_of_a_billing_service_are_told_apart,
    "mixed/billing-service"
);
cases!(right_and_wrong_months_of_a_dashboard_are_told_apart, "mixed/dashboard");

fn said(group: &str, code: &str) -> String {
    marked_cases::message(COMMAND, group, "src/dates.ts", code)
}

#[test]
fn a_month_that_is_read_is_answered_with_the_first_day() {
    let back = "export function key(i: number) {\n  const d = new Date();\n  d.setMonth(d.getMonth() - i);\n  \
                return d.toISOString().slice(0, 7);\n}\n";
    let ahead = "export function key() {\n  const d = new Date();\n  d.setUTCMonth(d.getUTCMonth() + 1);\n  \
                 return d.toISOString().slice(0, 7);\n}\n";
    let expected_back = "`d.setMonth(d.getMonth() - i)` gives the wrong month at the end of a month: one month before \
                         31 March becomes 3 March, because February has no 31st. Call `d.setDate(1)` before it.";
    let expected_ahead = "`d.setUTCMonth(d.getUTCMonth() + 1)` gives the wrong month at the end of a month: one month \
                          after 31 January becomes 3 March, because February has no 31st. Call `d.setUTCDate(1)` \
                          before it.";
    assert_eq!(said("back", back), expected_back);
    assert_eq!(said("ahead", ahead), expected_ahead);
}

#[test]
fn a_month_that_is_read_from_a_new_date_is_answered_with_day_one() {
    let code = "export function key() {\n  const now = new Date();\n  const next = new Date(now.getFullYear(), \
                now.getMonth() + 1, now.getDate());\n  return next.toISOString().slice(0, 7);\n}\n";
    let expected = "`new Date(now.getFullYear(), now.getMonth() + 1, now.getDate())` gives the wrong month at the end \
                    of a month: one month after 31 January becomes 3 March, because February has no 31st. Write `1` \
                    instead of `now.getDate()`.";
    assert_eq!(said("made", code), expected);
}

#[test]
fn a_day_that_is_set_too_late_is_moved_up() {
    let code = "export function reset() {\n  const next = new Date();\n  next.setMonth(next.getMonth() + 1);\n  \
                next.setDate(1);\n  return next;\n}\n";
    let expected = "`next.setMonth(next.getMonth() + 1)` skips a month at the end of a month: one month after \
                    31 January becomes 3 March, because February has no 31st, and `next.setDate(1)` comes too late. \
                    Call `next.setDate(1)` before it.";
    assert_eq!(said("late", code), expected);
}

#[test]
fn a_month_end_is_answered_with_both_values_in_one_call() {
    let code = "export function endOfMonth() {\n  const date = new Date();\n  date.setMonth(date.getMonth() + 1);\n  \
                date.setDate(0);\n  return date;\n}\n";
    let expected = "`date.setMonth(date.getMonth() + 1)` gives the wrong month at the end of a month: one month after \
                    31 January becomes 3 March, because February has no 31st, so `date.setDate(0)` ends in the wrong \
                    month. Write `date.setMonth(date.getMonth() + 1, 0)` instead of both.";
    assert_eq!(said("end", code), expected);
}

#[test]
fn a_due_date_is_answered_with_a_step_back_to_the_last_day() {
    let code = "export function nextDueDate(from: Date) {\n  const due = new Date(from);\n  \
                due.setMonth(due.getMonth() + 1);\n  return due;\n}\n";
    let expected = "`due.setMonth(due.getMonth() + 1)` goes past the end of a shorter month: one month after \
                    31 January becomes 3 March, because February has no 31st. Keep the day before it, \
                    `const day = due.getDate()`, and go back to the last day of the month after it: \
                    `if (due.getDate() !== day) due.setDate(0)`.";
    assert_eq!(said("due", code), expected);
}

#[test]
fn a_due_date_without_a_variable_is_answered_with_a_capped_day() {
    let code = "export const invoice = (sent: Date) => ({\n  dueDate: new Date(sent.getFullYear(), sent.getMonth() + 1, \
                sent.getDate()),\n});\n";
    let expected = "`new Date(sent.getFullYear(), sent.getMonth() + 1, sent.getDate())` goes past the end of a \
                    shorter month: one month after 31 January becomes 3 March, because February has no 31st. Keep the \
                    date in a variable, and go back to the last day of the month with `setDate(0)` when its day has \
                    changed.";
    assert_eq!(said("field", code), expected);
}

#[test]
fn a_due_date_that_moves_in_a_loop_is_counted_from_the_first_one() {
    let code = "export function advance(from: Date, now: Date) {\n  const nextRun = new Date(from);\n  \
                while (nextRun <= now) {\n    nextRun.setMonth(nextRun.getMonth() + 1);\n  }\n  return nextRun;\n}\n";
    let expected = "`nextRun.setMonth(nextRun.getMonth() + 1)` goes past the end of a shorter month: one month after \
                    31 January becomes 3 March, because February has no 31st. Count every date from the first one, \
                    and go back to the last day of the month with `setDate(0)` when its day has changed.";
    assert_eq!(said("loop", code), expected);
}

#[test]
fn a_date_that_is_copied_and_moved_again_and_again_is_followed_in_time() {
    let mut branches =
        String::from("export function nextDueDate(from: Date, on: boolean) {\n  let due = new Date(from);\n");
    let mut calls = String::from("const f0 = (date: Date) => new Date(date);\n");
    for step in 1..=40 {
        branches.push_str(&format!("  if (on) due = new Date(due.getTime() + {step});\n"));
    }
    for step in 1..=200 {
        let last = step - 1;
        calls.push_str(&format!(
            "const f{step} = (date: Date) => new Date(+f{last}(date) + +f{last}(date));\n"
        ));
    }
    branches.push_str("  «due.setMonth(due.getMonth() + 1)»;\n  return due;\n}\n");
    calls.push_str("export function show() {\n  const d = f200(new Date(0));\n  d.setMonth(d.getMonth() + 1);\n");
    calls.push_str("  return d.toISOString().slice(0, 7);\n}\n");
    let cases = format!("=== branches\n--- src/due.ts\n{branches}=== calls\n--- src/calls.ts\n{calls}");
    let started = std::time::Instant::now();
    marked_cases::assert_cases(COMMAND, "followed", &cases);
    assert!(started.elapsed().as_secs() < 5, "took {:?}", started.elapsed());
}
