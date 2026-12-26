//! What `failed-read-as-empty` reports and leaves alone. `« »` in a case marks the value that hides the failure; a case
//! without marks is silent. The rule reads one project at a time, so every case is a project of its own.
mod failed_read;

use failed_read::{assert_cases, lines_accepting, messages};

macro_rules! cases {
    ($name:ident, $file:literal) => {
        #[test]
        fn $name() {
            assert_cases(
                stringify!($name),
                include_str!(concat!("failed_read/", $file, ".txt")),
            );
        }
    };
}

cases!(
    work_that_an_empty_list_skips_and_that_later_code_relies_on,
    "reported/skipped_work"
);
cases!(something_made_again_because_the_lookup_failed, "reported/made_again");
cases!(
    a_stored_value_overwritten_with_what_was_built_on_the_default,
    "reported/written_back"
);
cases!(every_way_to_write_the_default_counts, "reported/forms");
cases!(the_default_of_a_helper_is_followed_to_its_callers, "reported/helpers");

cases!(a_default_that_is_only_shown_is_silent, "silent/shown");
cases!(a_default_that_stops_the_work_is_silent, "silent/refused");
cases!(a_failure_told_apart_from_nothing_is_silent, "silent/told_apart");
cases!(a_change_that_does_no_harm_is_silent, "silent/harmless_change");
cases!(code_that_does_not_show_enough_is_silent, "silent/unclear");
cases!(what_belongs_to_another_rule_or_to_no_rule_is_silent, "silent/elsewhere");

cases!(
    right_and_wrong_routes_of_one_server_are_told_apart,
    "mixed/account_server"
);
cases!(only_what_is_really_made_twice_is_reported, "real_code/made_again");
cases!(stored_settings_and_lists_that_are_lost_are_reported, "real_code/lost");
cases!(every_good_way_to_handle_the_failure_is_silent, "real_code/ways_out");
cases!(a_store_that_refuses_a_second_one_under_its_name_is_silent, "kinds/keys");
cases!(
    one_more_of_something_that_may_be_there_twice_is_silent,
    "kinds/one_more"
);
cases!(calls_that_never_return_stop_the_work, "kinds/stops");
cases!(an_answer_that_tells_of_the_failure_is_silent, "kinds/told");
cases!(work_that_is_made_up_for_or_only_closes_down_is_silent, "kinds/work");
cases!(the_harm_next_to_each_silent_kind_is_reported, "kinds/reported");
cases!(skipped_work_that_nothing_relies_on_is_silent, "near/skipped_work");
cases!(a_second_one_that_does_no_harm_is_silent, "near/made_again");
cases!(mistakes_that_look_like_the_silent_kinds_are_reported, "near/reported");
cases!(closing_what_the_program_holds_is_silent, "near/closed_down");
cases!(
    closing_a_stored_thing_held_by_a_client_is_reported,
    "near/closed_things"
);
cases!(
    right_and_wrong_callers_of_one_repository_are_told_apart,
    "mixed/workspace_module"
);

const ADVICE: &str = "Let the failure through, stop with an answer that says it failed, or return a result that \
                      tells \"none\" from \"could not load\".";

#[test]
fn the_message_for_skipped_work_names_the_read_the_skipped_call_and_the_line_that_relies_on_it() {
    let text = "import { listSessions, revokeSession } from './sessions';
export async function signOut(userId: string) {
  const sessions = await listSessions(userId).catch(() => []);
  for (const session of sessions) await revokeSession(session.id);
  return { ok: true };
}
";
    let expected = format!(
        "When `listSessions` fails, this default reads as \"nothing found\": `revokeSession` on line 4 is skipped, and \
         line 5 goes on as if it had run. {ADVICE}"
    );
    assert_eq!(messages("skipped", &[("src/reset.ts", text)]), [expected]);
}

#[test]
fn the_message_for_something_made_again_names_the_call_that_makes_it() {
    let text = "import { db } from './db';
export async function customerFor(email: string) {
  const customer = await db.customer.findFirst({ where: { email } }).catch(() => null);
  return customer ?? db.customer.create({ data: { email } });
}
";
    let expected = format!(
        "When `db.customer.findFirst` fails, this default reads as \"nothing found\", and `db.customer.create` on line 4 \
         runs although there may be one already. {ADVICE}"
    );
    assert_eq!(messages("again", &[("src/customers.ts", text)]), [expected]);
}

#[test]
fn the_message_for_a_value_written_back_says_that_the_stored_one_is_lost() {
    let text = "import { getPreferences, savePreferences } from './preferences-store';
export async function setTheme(userId: string, theme: string) {
  const preferences = await getPreferences(userId).catch(() => ({}));
  await savePreferences(userId, { ...preferences, theme });
}
";
    let expected = format!(
        "When `getPreferences` fails, this default reads as \"nothing found\", and `savePreferences` on line 4 replaces \
         what is stored with it. {ADVICE}"
    );
    assert_eq!(messages("written", &[("src/preferences.ts", text)]), [expected]);
}

#[test]
fn the_message_names_the_file_of_a_caller_elsewhere() {
    let sessions = "import { db } from './db';
export const sessionsOf = (id: string) => db.session.findMany({ where: { id } }).catch(() => []);
";
    let reset = "import { sessionsOf } from './sessions';
import { revokeSession } from './revoke';
export async function signOut(userId: string) {
  for (const session of await sessionsOf(userId)) await revokeSession(session.id);
  return { ok: true };
}
";
    let expected = format!(
        "When `db.session.findMany` fails, this default reads as \"nothing found\": `revokeSession` on line 4 of \
         `src/reset.ts` is skipped, and line 5 goes on as if it had run. {ADVICE}"
    );
    assert_eq!(
        messages("caller", &[("src/reset.ts", reset), ("src/sessions.ts", sessions)]),
        [expected]
    );
}

#[test]
fn the_message_names_the_read_that_leaves_the_value_empty() {
    let text = "import { createOrder, getOrder, listLines } from './orders';
export async function open(id: string) {
  let order = null;
  let lines = [];
  try {
    order = await getOrder(id);
    lines = await listLines(id);
  } catch {}
  if (!order) order = await createOrder(id);
  return { order, lines };
}
";
    let expected = format!(
        "When `getOrder` fails, this default reads as \"nothing found\", and `createOrder` on line 9 runs although \
         there may be one already. {ADVICE}"
    );
    assert_eq!(messages("first-read", &[("src/orders.ts", text)]), [expected]);
}

const TOLD: &str = "import { db, logger, Sentry, revokeSession } from './lib';
export async function silent(id: string) {
  const sessions = await db.session.findMany({ where: { id } }).catch(() => []);
  for (const session of sessions) await revokeSession(session.id);
  return { ok: true };
}
export async function logged(id: string) {
  const sessions = await db.session.findMany({ where: { id } }).catch((error) => {
    logger.error('sessions', error);
    return [];
  });
  for (const session of sessions) await revokeSession(session.id);
  return { ok: true };
}
export async function reported(id: string) {
  let sessions = [];
  try {
    sessions = await db.session.findMany({ where: { id } });
  } catch (error) {
    Sentry.captureException(error);
  }
  for (const session of sessions) await revokeSession(session.id);
  return { ok: true };
}
export async function loggedUnlessMissing(id: string) {
  const user = await db.user.findFirst({ where: { email: id } }).catch((error) => {
    if (error.status !== 404) console.error(error);
    return null;
  });
  return user ?? db.user.create({ data: { email: id } });
}
async function sessionsOf(id: string) {
  try {
    return await db.session.findMany({ where: { id } });
  } catch (error) {
    logger.warn(error);
    return [];
  }
}
export async function throughAHelper(id: string) {
  for (const session of await sessionsOf(id)) await revokeSession(session.id);
  return { ok: true };
}
";

#[test]
fn a_log_line_is_enough_only_where_the_project_accepts_it() {
    assert_eq!(messages("told", &[("src/a.ts", TOLD)]).len(), 5);
    assert_eq!(lines_accepting("log", TOLD), [3]);
    assert_eq!(lines_accepting("report,log", TOLD), [3]);
}

#[test]
fn a_report_to_an_error_service_can_be_accepted_without_plain_log_lines() {
    assert_eq!(lines_accepting("report", TOLD), [3, 10, 28, 37]);
}

/// Who hears of the failure from one line in the handler, where only a report is enough.
fn is_report(line: &str) -> bool {
    let text = format!(
        "import {{ db, Sentry, Bugsnag, rollbar, reportToSentry, revokeSession }} from './lib';
export async function f(id: string) {{
  const sessions = await db.session.findMany({{ where: {{ id }} }}).catch((error) => {{
    {line}
    return [];
  }});
  for (const session of sessions) await revokeSession(session.id);
  return {{ ok: true }};
}}
"
    );
    assert!(lines_accepting("log", &text).is_empty(), "a log at least: {line}");
    lines_accepting("report", &text).is_empty()
}

#[test]
fn only_a_call_that_sends_something_to_an_error_service_is_a_report() {
    let reports = [
        "Sentry.captureException(error);",
        "Sentry.captureMessage('sessions');",
        "Sentry.captureEvent({ message: 'sessions' });",
        "Sentry.withScope((scope) => { scope.setTag('id', id); Sentry.captureException(error); });",
        "Sentry.withScope((scope) => scope.captureException(error));",
        "Sentry.withScope(function (scope) { scope.captureException(error); });",
        "Bugsnag.notify(error);",
        "rollbar.error('sessions', error);",
        "rollbar.warning(error);",
        "reportToSentry(error);",
    ];
    let logs = [
        "Sentry.addBreadcrumb({ message: 'sessions' });",
        "Sentry.logger.info('sessions');",
        "Sentry.logger.error('sessions');",
        "Sentry.setTag('sessions', 'failed');",
        "Sentry.withScope((scope) => { scope.setTag('id', id); });",
        "Sentry.withScope((scope) => { console.error(error); });",
        "Bugsnag.leaveBreadcrumb('sessions');",
        "rollbar.configure({ enabled: true });",
        "console.error(error);",
    ];
    assert_eq!(
        reports.iter().filter(|line| !is_report(line)).collect::<Vec<_>>(),
        Vec::<&&str>::new()
    );
    assert_eq!(
        logs.iter().filter(|line| is_report(line)).collect::<Vec<_>>(),
        Vec::<&&str>::new()
    );
}
