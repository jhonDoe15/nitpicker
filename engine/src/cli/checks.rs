//! The TypeScript checks that each take a file list, by the name of their command.
use crate::typescript;

type Check = (&'static str, fn(&[String]));

const CHECKS: &[Check] = &[
    ("list-item-fetch", typescript::row_fetches::run),
    ("undefined-client-env", typescript::client_env::run),
    ("work-outlives-timeout", typescript::outlived_timeout::run),
    ("request-without-route", typescript::missing_routes::run),
    ("server-action-without-auth", typescript::server_actions::run),
    ("stale-prop-copy", typescript::stale_copy::run),
    ("no-imported-state-change", typescript::imported_state::run),
    ("lossy-json-type", typescript::lossy_json::run),
    ("lost-update", typescript::lost_updates::run),
    ("unchanged-search-in-loop", typescript::unchanged_search::run),
    ("failed-read-as-empty", typescript::failures::reads::run),
    ("rescanned-stream-text", typescript::rescanned_stream::run),
    ("overwritten-merge", typescript::overwritten::merges::run),
    ("overwritten-optional-spread", typescript::overwritten::halves::run),
    ("ignored-falsy-value", typescript::ignored_falsy::run),
    ("skipped-month", typescript::skipped_month::run),
    ("unrounded-cents", typescript::unrounded_cents::run),
    ("payment-amount-from-request", typescript::payment_amounts::run),
    ("stored-secret-in-response", typescript::stored_secrets::run),
    ("row-change-without-effect", typescript::row_changes::run),
    ("unverified-token-trusted", typescript::unverified_tokens::run),
    ("skipped-request-validation", typescript::request_rules::run),
    ("hidden-job-failure", typescript::hidden_failure::run),
    ("query-outside-transaction", typescript::outside_transaction::run),
];

pub fn run(command: &str, rest: &[String]) {
    let Some((_, check)) = CHECKS.iter().find(|(name, _)| *name == command) else {
        unreachable!("{command} is listed in cli::help but not run");
    };
    check(rest);
}
