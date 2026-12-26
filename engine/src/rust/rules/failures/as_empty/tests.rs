use super::FailedReadAsEmpty;
use crate::engine::FileRule;
use crate::rust::rules::failures::cases::{case, check, check_silent, found};

fn rule() -> Box<dyn FileRule> {
    Box::new(FailedReadAsEmpty::default())
}

#[test]
fn a_removal_that_an_empty_answer_skips_and_that_later_code_relies_on() {
    check(rule, "read-skipped", include_str!("cases/reported/skipped.txt"));
}

#[test]
fn something_is_made_again_because_the_lookup_failed() {
    check(rule, "read-made-again", include_str!("cases/reported/made_again.txt"));
}

#[test]
fn a_stored_value_is_overwritten_with_what_was_built_on_the_default() {
    check(
        rule,
        "read-written-back",
        include_str!("cases/reported/written_back.txt"),
    );
}

#[test]
fn the_default_of_a_helper_is_followed_to_its_callers() {
    check(rule, "read-helpers", include_str!("cases/reported/helpers.txt"));
}

#[test]
fn right_and_wrong_routes_of_one_service_are_told_apart() {
    check(rule, "read-mixed", include_str!("cases/reported/mixed.txt"));
}

#[test]
fn a_failure_told_apart_from_nothing_is_silent() {
    check_silent(rule, "read-told-apart", include_str!("cases/silent/told_apart.txt"));
}

#[test]
fn a_default_that_does_no_harm_is_silent() {
    check_silent(rule, "read-harmless", include_str!("cases/silent/harmless.txt"));
}

#[test]
fn what_belongs_to_another_rule_or_to_no_rule_is_silent() {
    check_silent(rule, "read-elsewhere", include_str!("cases/silent/elsewhere.txt"));
}

fn told(name: &str, files: &[(&str, &str)]) -> Vec<(usize, usize, String)> {
    let found = found(rule().as_ref(), name, &case(name, "", files));
    found
        .into_iter()
        .map(|one| (one.line, one.column, one.message))
        .collect()
}

const ADVICE: &str = "Let the failure through, or log it and return a result that tells \"none\" from \
    \"could not load\".";

#[test]
fn the_message_for_skipped_work_names_the_skipped_call_and_the_line_that_relies_on_it() {
    let text = "async fn sign_out(sessions: &Sessions, user: i64) -> Result<(), Error> {
    let open = sessions.list_for_user(user).await.ok().unwrap_or_default();
    for session in open {
        sessions.revoke(session.id).await?;
    }
    Ok(())
}
";
    let expected = format!(
        "When `sessions.list_for_user` fails, that reads as \"nothing found\" here: `sessions.revoke` on line 4 is \
         skipped, and line 6 goes on as if it had run. {ADVICE}"
    );
    assert_eq!(told("read-message-skipped", &[("src/a.rs", text)]), [(2, 51, expected)]);
}

#[test]
fn the_message_for_something_made_again_names_the_call_that_makes_it() {
    let text = "async fn customer_for(billing: &Billing, email: &str) -> Result<Customer, Error> {
    if let Ok(customer) = billing.find_customer(email).await {
        return Ok(customer);
    }
    billing.create_customer(email).await
}
";
    let expected = format!(
        "When `billing.find_customer` fails, that reads as \"nothing found\" here, and `billing.create_customer` on \
         line 5 runs although there may be one already. {ADVICE}"
    );
    assert_eq!(told("read-message-again", &[("src/a.rs", text)]), [(2, 12, expected)]);
}

#[test]
fn the_message_for_a_value_written_back_says_that_the_stored_one_is_lost() {
    let text = "async fn follow(store: &Store, user: i64, other: i64) -> Result<(), Error> {
    let mut following = match store.load_following(user).await {
        Ok(following) => following,
        Err(_) => Vec::new(),
    };
    following.push(other);
    store.save_following(user, &following).await
}
";
    let expected = format!(
        "When `store.load_following` fails, that reads as \"nothing found\" here, and `store.save_following` on line 7 \
         replaces what is stored with it. {ADVICE}"
    );
    assert_eq!(told("read-message-written", &[("src/a.rs", text)]), [(4, 9, expected)]);
}

#[test]
fn the_message_names_a_query_and_the_file_of_a_caller_elsewhere() {
    let sessions = "pub async fn sessions_of(pool: &PgPool) -> Vec<i64> {
    sqlx::query_scalar(\"SELECT id FROM sessions\").fetch_all(pool).await.unwrap_or_default()
}
";
    let caller = "use crate::sessions::sessions_of;
async fn sign_out(pool: &PgPool) -> sqlx::Result<()> {
    for id in sessions_of(pool).await {
        sqlx::query(\"DELETE FROM sessions WHERE id = $1\").bind(id).execute(pool).await?;
    }
    Ok(())
}
";
    let expected = format!(
        "When this query fails, that reads as \"nothing found\" here: the `DELETE` on line 4 of `src/a.rs` is skipped, \
         and line 6 goes on as if it had run. {ADVICE}"
    );
    let files = [
        ("src/a.rs", caller),
        ("src/lib.rs", "mod a;\nmod sessions;\n"),
        ("src/sessions.rs", sessions),
    ];
    assert_eq!(told("read-message-caller", &files), [(2, 73, expected)]);
}
