use super::UncommittedTransaction;
use crate::rust::rules::{lines, messages};

const APP: &str = "tests/fixtures/rust/rules/sql/src/a.rs";

fn found(body: &str) -> Vec<usize> {
    let path = format!("{}/{APP}", env!("CARGO_MANIFEST_DIR"));
    lines(&UncommittedTransaction, &path, body)
}

const UPDATE: &str = "sqlx::query(\"UPDATE accounts SET balance = 0\").execute(&mut *tx).await?;";

fn saved(after: &str) -> String {
    format!(
        "async fn f(pool: &PgPool) -> Result<()> {{\n    let mut tx = pool.begin().await?;\n    {UPDATE}\n{after}\n}}\n"
    )
}

#[test]
fn a_write_with_no_commit_is_reported_at_the_begin() {
    assert_eq!(found(&saved("    Ok(())")), [2]);
    let macros = "async fn f(pool: &PgPool) -> Result<()> {\n    let mut tx = pool.begin().await?;\n\
        sqlx::query!(\"insert into t values ($1)\", 1).execute(&mut *tx).await?;\n    Ok(())\n}\n";
    assert_eq!(found(macros), [2]);
    let returning = "async fn f(pool: &PgPool) -> Result<i64> {\n    let mut tx = pool.begin().await?;\n\
        let id = sqlx::query(\"INSERT INTO t DEFAULT VALUES RETURNING id\").fetch_one(&mut *tx).await?;\n\
        Ok(id)\n}\n";
    assert_eq!(found(returning), [2]);
}

#[test]
fn each_driver_is_read() {
    let postgres = "async fn f(client: &mut Client) -> Result<()> {\n    let tx = client.transaction().await?;\n\
        tx.execute(&statement, &[]).await?;\n    Ok(())\n}\n";
    assert_eq!(found(postgres), [2]);
    let sqlite = "fn f(conn: &mut Connection) -> Result<()> {\n    let tx = conn.transaction()?;\n\
        tx.execute(\"DELETE FROM t\", [])?;\n    Ok(())\n}\n";
    assert_eq!(found(sqlite), [2]);
    let prepared = "fn f(conn: &mut Connection) -> Result<()> {\n    let tx = conn.unchecked_transaction()?;\n\
        tx.prepare(\"INSERT INTO t VALUES (1)\")?.execute([])?;\n    Ok(())\n}\n";
    assert_eq!(found(prepared), [2]);
}

#[test]
fn a_commit_keeps_the_writes() {
    assert_eq!(found(&saved("    tx.commit().await?;\n    Ok(())")), [0usize; 0]);
    let branch =
        "    if x {\n        tx.commit().await?;\n        return Ok(());\n    }\n    tx.commit().await?;\n    Ok(())";
    assert_eq!(found(&saved(branch)), [0usize; 0]);
}

#[test]
fn a_success_return_before_the_commit_is_reported_with_its_line() {
    let early = saved("    if skip {\n        return Ok(());\n    }\n    tx.commit().await?;\n    Ok(())");
    assert_eq!(found(&early), [2]);
    let path = format!("{}/{APP}", env!("CARGO_MANIFEST_DIR"));
    let text = messages_at(&path, &early);
    assert!(text.contains("on line 5"), "{text}");
}

fn messages_at(path: &str, text: &str) -> String {
    crate::rust::rules::found(&UncommittedTransaction, path, text)
        .into_iter()
        .map(|found| found.message)
        .collect()
}

#[test]
fn error_exits_and_deliberate_rollbacks_pass() {
    let error = "    if x {\n        return Err(Error::Full);\n    }\n    tx.commit().await?;\n    Ok(())";
    assert_eq!(found(&saved(error)), [0usize; 0]);
    let rolled =
        "    if x {\n        tx.rollback().await?;\n        return Ok(());\n    }\n    tx.commit().await?;\n    Ok(())";
    assert_eq!(found(&saved(rolled)), [0usize; 0]);
    let dry = "    if dry_run {\n        return Ok(());\n    }\n    tx.commit().await?;\n    Ok(())";
    assert_eq!(found(&saved(dry)), [0usize; 0]);
    assert_eq!(found(&saved("    Err(Error::Always)")), [0usize; 0]);
}

#[test]
fn a_return_after_a_write_that_changed_nothing_passes() {
    let none = "async fn f(pool: &PgPool) -> Result<bool> {\n    let mut tx = pool.begin().await?;\n\
        let done = sqlx::query(\"DELETE FROM t\").execute(&mut *tx).await?;\n    if done.rows_affected() == 0 {\n\
        return Ok(false);\n    }\n    tx.commit().await?;\n    Ok(true)\n}\n";
    assert_eq!(found(none), [0usize; 0]);
    let conflict = "async fn f(pool: &PgPool) -> Result<bool> {\n    let mut tx = pool.begin().await?;\n\
        let Some(id) = sqlx::query(\"INSERT INTO t ON CONFLICT DO NOTHING RETURNING id\")\
        .fetch_optional(&mut *tx).await? else {\n\
        return Ok(false);\n    };\n    tx.commit().await?;\n    Ok(true)\n}\n";
    assert_eq!(found(conflict), [0usize; 0]);
}

#[test]
fn a_transaction_that_only_reads_passes() {
    let read = "async fn f(pool: &PgPool) -> Result<()> {\n    let mut tx = pool.begin().await?;\n\
        sqlx::query(\"SET TRANSACTION ISOLATION LEVEL SERIALIZABLE\").execute(&mut *tx).await?;\n\
        let rows = sqlx::query(\"-- all\\n SELECT 1\").fetch_all(&mut *tx).await?;\n    Ok(())\n}\n";
    assert_eq!(found(read), [0usize; 0]);
}

#[test]
fn a_transaction_handed_on_passes() {
    for handed in [
        "    Ok(tx)",
        "    finish(tx).await",
        "    self.tx = Some(tx);\n    Ok(())",
        "    tx.set_drop_behavior(DropBehavior::Commit);\n    Ok(())",
        "    let held = Unit { tx };\n    held.save()",
    ] {
        assert_eq!(found(&saved(handed)), [0usize; 0], "{handed}");
    }
}

#[test]
fn a_helper_lent_the_transaction_cannot_commit_it() {
    assert_eq!(found(&saved("    audit(&mut tx).await?;\n    Ok(())")), [2]);
}

#[test]
fn closures_that_commit_tests_and_crates_without_a_driver_pass() {
    let closure = "async fn f(conn: &mut Conn) -> Result<()> {\n\
        let done = conn.transaction(|c| c.execute(\"DELETE FROM t\"));\n    Ok(())\n}\n";
    assert_eq!(found(closure), [0usize; 0]);
    let tested = format!("#[cfg(test)]\nmod tests {{\n    {}}}\n", saved("    Ok(())"));
    assert_eq!(found(&tested), [0usize; 0]);
    assert_eq!(messages(&UncommittedTransaction, &saved("    Ok(())")), [""; 0]);
}

#[test]
fn a_begin_behind_error_mapping_is_read_and_a_plain_begin_is_not_a_transaction() {
    let mapped = saved("    Ok(())").replace("begin().await?", "begin().await.context(\"b\")?");
    assert_eq!(found(&mapped), [2]);
    let staged = "fn f(index: &mut Index) -> Result<()> {\n    let mut staged = index.begin();\n\
                     staged.insert(k, 1);\n    Ok(())\n}\n";
    assert_eq!(found(staged), [0usize; 0]);
}

#[test]
fn exits_that_never_wrote_or_that_answer_what_was_read_pass() {
    let arms = format!(
        "async fn f(pool: &PgPool) -> Result<()> {{\n    let mut tx = pool.begin().await?;\n    match a {{\n        \
         A => {{ {UPDATE} }}\n        B => return Ok(()),\n    }}\n    tx.commit().await?;\n    Ok(())\n}}\n"
    );
    assert_eq!(found(&arms), [0usize; 0]);
    let stock = "    \
        let stock = sqlx::query(\"SELECT n FROM s\").fetch_one(&mut *tx).await?;\n    if stock < 0 {\n        \
        return Ok(());\n    }\n    tx.commit().await?;\n    Ok(())";
    assert_eq!(found(&saved(stock)), [0usize; 0]);
    assert_eq!(found(&saved("    return Err(Error::Always);")), [0usize; 0]);
    assert_eq!(found(&saved("    bail!(\"always\")")), [0usize; 0]);
}

#[test]
fn statements_that_lock_or_are_not_in_sight_are_not_writes() {
    for statement in [
        "sqlx::query(LOCK)",
        "sqlx::query(queries::LOCK)",
        "sqlx::query_file!(\"queries/a.sql\")",
        "sqlx::query(\"WITH a AS (SELECT 1 FOR UPDATE) SELECT 1\")",
        "sqlx::query(&format!(\"SET LOCAL app.shop = {shop}\"))",
    ] {
        let body = format!(
            "async fn f(pool: &PgPool) -> Result<()> {{\n    let mut tx = pool.begin().await?;\n    \
             {statement}.execute(&mut *tx).await?;\n    Ok(())\n}}\n"
        );
        assert_eq!(found(&body), [0usize; 0], "{statement}");
    }
}

#[test]
fn a_statement_built_from_no_text_in_sight_counts_as_a_write() {
    for statement in [
        "&statement!(orders)",
        "&insert_sql!(\"orders\", \"id\")",
        "&format!(\"{} VALUES ($1)\", INSERT)",
        "&format!(\"{verb} orders WHERE id = $1\")",
        "&format!(\"{cte} DELETE FROM orders\")",
        "&format!(\"/* {id} */ UPDATE {table} SET a = 1\")",
        "sqlx::AssertSqlSafe(format!(\"UPDATE {table} SET a = 1\"))",
    ] {
        let body = format!(
            "async fn f(pool: &PgPool) -> Result<()> {{\n    let mut tx = pool.begin().await?;\n    \
             sqlx::query({statement}).execute(&mut *tx).await?;\n    Ok(())\n}}\n"
        );
        assert_eq!(found(&body), [2], "{statement}");
    }
}

#[test]
fn a_statement_named_before_it_runs_is_read_where_it_is_written() {
    for (written, lines) in [
        ("let query = format!(\"SET LOCAL app.shop = '{shop}'\");", vec![]),
        ("let query = \"SELECT 1\";", vec![]),
        (
            "let text = format!(\"SELECT {column}\");\n    let query = sqlx::AssertSqlSafe(text);",
            vec![],
        ),
        ("let query = format!(\"DELETE FROM {table}\");", vec![2]),
        ("let query = format!(\"{verb} orders\");", vec![2]),
        (
            "let mut query = String::from(\"SELECT 1\");\n    query = other;",
            vec![2],
        ),
        ("let query = String::from(query);", vec![2]),
    ] {
        let body = format!(
            "async fn f(pool: &PgPool) -> Result<()> {{\n    let mut tx = pool.begin().await?;\n    {written}\n    \
             sqlx::query(&query).execute(&mut *tx).await?;\n    Ok(())\n}}\n"
        );
        assert_eq!(found(&body), lines, "{written}");
    }
}
