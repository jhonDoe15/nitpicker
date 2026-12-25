use super::FailedReadAsEmpty;
use crate::engine::FileRule;
use crate::rust::rules::failures::cases::{case, check, check_silent, found};
use std::time::{Duration, Instant};

fn rule() -> Box<dyn FileRule> {
    Box::new(FailedReadAsEmpty::default())
}

#[test]
fn shapes_of_public_code_that_do_harm_are_reported() {
    check(rule, "read-found", include_str!("cases/found/reported.txt"));
}

#[test]
fn shapes_of_public_code_that_do_no_harm_are_silent() {
    check_silent(rule, "read-found-silent", include_str!("cases/found/silent.txt"));
}

#[test]
fn a_helper_that_does_more_than_insert_still_replaces_what_is_stored() {
    check(rule, "read-found-saved", include_str!("cases/found/saved.txt"));
}

#[test]
fn an_insert_that_the_database_refuses_is_silent() {
    check_silent(rule, "read-found-refused", include_str!("cases/found/refused.txt"));
}

fn takes_less_than_a_second(name: &str, text: &str) {
    takes_less_than(Duration::from_secs(1), name, text);
}

fn takes_less_than(limit: Duration, name: &str, text: &str) {
    let start = Instant::now();
    found(rule().as_ref(), name, &case(name, "", &[("src/a.rs", text)]));
    assert!(start.elapsed() < limit, "{name} took {:?}", start.elapsed());
}

#[test]
fn a_list_that_is_given_again_under_forty_conditions_is_followed_in_time() {
    let again = "    if flags.next() { open = store.list_open(user).await.unwrap_or_default(); }\n".repeat(40);
    let text = format!(
        "pub async fn close(store: &Store, mut flags: Flags, user: i64) -> Result<(), Error> {{\n    \
         let mut open = store.list_open(user).await.unwrap_or_default();\n{again}    \
         for one in open {{ store.delete_open(one).await?; }}\n    Ok(())\n}}\n"
    );
    takes_less_than_a_second("read-forty-conditions", &text);
}

#[test]
fn forty_nested_conditions_and_matches_are_followed_in_time() {
    let open = "if flags.next() { match flags.kind() { Kind::A => { store.create_a(user).await?; } _ => {".repeat(20);
    let text = format!(
        "pub async fn close(store: &Store, mut flags: Flags, user: i64) -> Result<(), Error> {{\n    \
         let open = store.list_open(user).await.unwrap_or_default();\n    {open}\n    \
         for one in &open {{ store.delete_open(one).await?; }}\n{}\n    Ok(())\n}}\n",
        "} } }".repeat(20)
    );
    takes_less_than_a_second("read-nested-conditions", &text);
}

#[test]
fn a_chain_of_two_hundred_calls_is_followed_in_time() {
    let chain = ".into_iter().filter(|one| one.is_open())".repeat(100);
    let text = format!(
        "pub async fn close(store: &Store, user: i64) -> Result<(), Error> {{\n    \
         let open = store.list_open(user).await.unwrap_or_default(){chain};\n    \
         for one in open {{ store.delete_open(one).await?; }}\n    Ok(())\n}}\n"
    );
    takes_less_than_a_second("read-long-chain", &text);
}

#[test]
fn two_hundred_helpers_that_call_each_other_are_followed_in_time() {
    let helper = |at: usize| {
        let next = (at + 1) % 200;
        format!("async fn list_{at}(store: &Store) -> Vec<Row> {{ list_{next}(store).await }}\n")
    };
    let text = (0..200).map(helper).collect::<String>();
    takes_less_than_a_second("read-many-helpers", &text);
}

#[test]
fn four_hundred_reads_that_each_lose_their_failure_are_followed_in_time() {
    let read = "    let open = store.list_open(user).await.unwrap_or_default();\n    \
                for one in open { store.delete_open(one).await?; }\n"
        .repeat(400);
    let text =
        format!("pub async fn close(store: &Store, user: i64) -> Result<(), Error> {{\n{read}    Ok(())\n}}\n");
    takes_less_than(Duration::from_secs(10), "read-many-reads", &text);
}
