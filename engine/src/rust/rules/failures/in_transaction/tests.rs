use super::IgnoredFailureInTransaction;
use crate::engine::FileRule;
use crate::rust::rules::failures::cases::{case, check, check_silent, found};

fn rule() -> Box<dyn FileRule> {
    Box::new(IgnoredFailureInTransaction::default())
}

#[test]
fn every_way_to_drop_the_failure_of_a_statement_loses_the_other_writes() {
    check(rule, "tx-dropped", include_str!("cases/reported/dropped.txt"));
}

#[test]
fn a_failure_is_followed_through_the_helper_that_was_lent_the_transaction() {
    check(rule, "tx-helpers", include_str!("cases/reported/helpers.txt"));
}

#[test]
fn each_library_that_commits_without_an_error_is_read() {
    check(rule, "tx-libraries", include_str!("cases/reported/libraries.txt"));
}

#[test]
fn right_and_wrong_statements_of_one_service_are_told_apart() {
    check(rule, "tx-mixed", include_str!("cases/reported/mixed.txt"));
}

#[test]
fn a_failure_that_ends_the_transaction_is_silent() {
    check_silent(rule, "tx-handled", include_str!("cases/silent/handled.txt"));
}

#[test]
fn a_dropped_failure_that_loses_nothing_in_silence_is_silent() {
    check_silent(rule, "tx-harmless", include_str!("cases/silent/harmless.txt"));
}

#[test]
fn a_database_or_a_version_that_is_not_known_to_do_this_is_silent() {
    check_silent(rule, "tx-database", include_str!("cases/silent/database.txt"));
}

fn told(name: &str, dependencies: &str, text: &str) -> Vec<(usize, usize, String)> {
    let case = case(name, dependencies, &[("src/a.rs", text)]);
    found(rule().as_ref(), name, &case)
        .into_iter()
        .map(|one| (one.line, one.column, one.message))
        .collect()
}

const STARTS: &str = "When this fails, PostgreSQL cancels the whole transaction, but the failure is dropped here and";

#[test]
fn the_message_names_the_commit_and_a_write_that_is_lost() {
    let text = "async fn place(pool: &PgPool) -> sqlx::Result<()> {
    let mut tx = pool.begin().await?;
    sqlx::query(\"INSERT INTO orders VALUES (1)\").execute(&mut *tx).await?;
    let _ = sqlx::query(\"INSERT INTO notes VALUES (1)\").execute(&mut *tx).await;
    tx.commit().await
}
";
    let expected = format!(
        "{STARTS} `tx.commit()` on line 5 still answers `Ok`: the writes in `tx` are lost, the one on line 3 included. \
         Pass the failure on, or run this in a savepoint (`tx.begin()`)."
    );
    assert_eq!(told("tx-message", "", text), [(4, 13, expected)]);
}

#[test]
fn the_message_for_a_loop_names_the_other_passes() {
    let text =
        "async fn import(client: &mut tokio_postgres::Client, ids: &[i64]) -> Result<(), tokio_postgres::Error> {
    let tx = client.transaction().await?;
    for id in ids {
        if let Err(error) = tx.execute(\"INSERT INTO items VALUES ($1)\", &[id]).await {
            tracing::warn!(%error, \"skipped\");
        }
    }
    tx.commit().await
}
";
    let expected = format!(
        "{STARTS} `tx.commit()` on line 8 still answers `Ok`: the writes in `tx` are lost, those of the other passes \
         included. Pass the failure on, or run this in a savepoint (`tx.transaction()`)."
    );
    assert_eq!(
        told("tx-message-loop", "tokio-postgres = \"0.7\"\n", text),
        [(4, 29, expected)]
    );
}

#[test]
fn the_message_for_a_closure_names_the_closure() {
    let text = "fn place(conn: &mut PgConnection, order: &NewOrder, note: &NewNote) -> QueryResult<()> {
    conn.transaction(|conn| {
        diesel::insert_into(orders::table).values(order).execute(conn)?;
        diesel::insert_into(notes::table).values(note).execute(conn).ok();
        Ok(())
    })
}
";
    let expected = format!(
        "{STARTS} the transaction on line 2 still answers `Ok`: the writes in it are lost, the one on line 3 included. \
         Pass the failure on, or run this in a savepoint (`conn.transaction(..)`)."
    );
    let diesel = "diesel = { version = \"2.2\", features = [\"postgres\"] }\n";
    assert_eq!(told("tx-message-closure", diesel, text), [(4, 9, expected)]);
}

#[test]
fn the_message_in_a_helper_names_the_first_caller_that_commits() {
    let text = "async fn close(pool: &PgPool, id: i64) -> sqlx::Result<()> {
    let mut tx = pool.begin().await?;
    sqlx::query(\"DELETE FROM teams WHERE id = $1\").bind(id).execute(&mut *tx).await?;
    record(&mut tx, id).await;
    tx.commit().await
}
async fn record(tx: &mut Transaction<'_, Postgres>, id: i64) {
    let _ = sqlx::query(\"INSERT INTO audit VALUES ($1)\").bind(id).execute(&mut **tx).await;
}
";
    let expected = format!(
        "{STARTS} `tx.commit()` in `close` (line 5 of `src/a.rs`) still answers `Ok`: the writes in `tx` are lost, the \
         one on line 3 included. Pass the failure on, or run this in a savepoint (`tx.begin()`)."
    );
    assert_eq!(told("tx-message-helper", "", text), [(8, 13, expected)]);
}

#[test]
fn further_ways_to_open_a_transaction_and_to_drop_a_failure_are_read() {
    check(rule, "tx-more", include_str!("cases/reported/more.txt"));
}

#[test]
fn further_ways_to_keep_a_failure_are_silent() {
    check_silent(rule, "tx-more-silent", include_str!("cases/silent/more.txt"));
}

#[test]
fn what_the_transaction_kept_or_told_later_is_silent() {
    check_silent(rule, "tx-review-silent", include_str!("cases/silent/review.txt"));
}

#[test]
fn a_result_with_a_name_and_a_transaction_that_is_cancelled_already_are_silent() {
    check_silent(rule, "tx-names-silent", include_str!("cases/silent/names.txt"));
}

#[test]
fn what_looks_kept_or_told_but_is_not_is_reported() {
    check(rule, "tx-review", include_str!("cases/reported/review.txt"));
}

#[test]
fn the_message_names_the_file_of_the_lost_write_when_it_is_another_one() {
    let caller = "async fn close(pool: &PgPool, id: i64) -> sqlx::Result<()> {
    let mut tx = pool.begin().await?;
    sqlx::query(\"DELETE FROM teams WHERE id = $1\").bind(id).execute(&mut *tx).await?;
    crate::audit::record(&mut tx, id).await;
    tx.commit().await
}
";
    let helper = "pub async fn record(tx: &mut PgConnection, id: i64) {
    let _ = sqlx::query(\"INSERT INTO audit VALUES ($1)\").bind(id).execute(&mut *tx).await;
}
";
    let files = [("src/a.rs", caller), ("src/audit.rs", helper)];
    let findings = found(rule().as_ref(), "tx-message-file", &case("message", "", &files));
    let messages: Vec<String> = findings.into_iter().map(|finding| finding.message).collect();
    let expected = format!(
        "{STARTS} `tx.commit()` in `close` (line 5 of `src/a.rs`) still answers `Ok`: the writes in `tx` are lost, the \
         one on line 3 of `src/a.rs` included. Pass the failure on, or run this in a savepoint (`tx.begin()`)."
    );
    assert_eq!(messages, [expected]);
}

fn many_paths(calls: usize) -> String {
    let mut text = "async fn load(pool: &PgPool, id: i64) -> sqlx::Result<()> {
    let mut tx = pool.begin().await?;
    sqlx::query(\"INSERT INTO items VALUES (1)\").execute(&mut *tx).await?;
    step(&mut tx).await?;
    tx.commit().await
}
async fn step(tx: &mut PgConnection) -> sqlx::Result<()> {
"
    .to_string();
    text.push_str(&"    step(tx).await.ok();\n    other(tx).await.ok();\n".repeat(calls));
    text.push_str("    Ok(())\n}\nasync fn other(tx: &mut PgConnection) -> sqlx::Result<()> {\n");
    text.push_str(&"    step(tx).await.ok();\n".repeat(calls));
    text.push_str("    sqlx::query(\"SELECT 1\").execute(&mut *tx).await.ok();\n    Ok(())\n}\n");
    text
}

#[test]
fn helpers_that_call_each_other_many_times_are_read_once() {
    let text = many_paths(150);
    let findings = found(
        rule().as_ref(),
        "tx-many-paths",
        &case("many paths", "", &[("src/a.rs", &text)]),
    );
    let last = text.lines().position(|line| line.contains("SELECT 1")).map(|at| at + 1);
    assert_eq!(
        findings.iter().map(|finding| Some(finding.line)).collect::<Vec<_>>(),
        [last]
    );
}
