use super::io;

const ADD: &str = "
async fn add_event(pool: &PgPool, order: i64) -> sqlx::Result<()> {
    sqlx::query(\"insert into events (order_id, kind) values ($1, 'closed')\").bind(order).execute(pool).await?;
    Ok(())
}
";

#[test]
fn two_inserts_into_one_table_are_left_when_a_helper_holds_one() {
    let close = |table: &str, second: &str| {
        format!(
            "{ADD}
async fn close(pool: &PgPool, orders: &[i64]) -> sqlx::Result<()> {{
    for order in orders {{
        sqlx::query(\"insert into {table} (order_id) values ($1)\").bind(order).execute(pool).await?;
        {second}
    }}
    Ok(())
}}
"
        )
    };
    let helper = "add_event(pool, *order).await?;";
    assert_eq!(io("direct-and-helper", &close("events", helper)), Vec::<usize>::new());
    assert_eq!(io("direct-and-other-helper", &close("audit", helper)).len(), 2);
    let twice = "add_event(pool, *order).await?;\n        add_event(pool, *order).await?;";
    let both = format!(
        "{ADD}
async fn close(pool: &PgPool, orders: &[i64]) -> sqlx::Result<()> {{
    for order in orders {{
        {twice}
    }}
    Ok(())
}}
"
    );
    assert_eq!(io("helper-twice", &both), Vec::<usize>::new());
}

#[test]
fn a_new_id_that_a_helper_returns_into_the_item_is_left() {
    let copy = |keep: &str| {
        format!(
            "
async fn add_group(pool: &PgPool, name: &str) -> sqlx::Result<i64> {{
    sqlx::query_scalar(\"insert into groups (name) values ($1) returning id\").bind(name).fetch_one(pool).await
}}
async fn copy(pool: &PgPool, users: &mut [User], seen: &mut Vec<i64>) -> sqlx::Result<()> {{
    for user in users.iter_mut() {{
        {keep}
    }}
    Ok(())
}}
"
        )
    };
    for (name, keep) in [
        ("id-assigned-at-once", "user.group_id = add_group(pool, &user.name).await?;"),
        ("id-assigned-later", "let id = add_group(pool, &user.name).await?;\n        user.group_id = id;"),
        ("id-wrapped", "user.group_id = Some(add_group(pool, &user.name).await?);"),
    ] {
        assert_eq!(io(name, &copy(keep)), Vec::<usize>::new(), "{name}");
    }
    let apart = "let id = add_group(pool, &user.name).await?;\n        seen.push(id);";
    assert_eq!(io("id-apart", &copy(apart)).len(), 1);
}

#[test]
fn an_insert_whose_new_id_goes_into_a_second_statement_is_left() {
    let orders = |first: &str, then: &str| {
        format!(
            "
async fn add_line(pool: &PgPool, order: i64, body: &str) -> sqlx::Result<()> {{
    sqlx::query(\"insert into lines (order_id, body) values ($1, $2)\").bind(order).bind(body).execute(pool).await?;
    Ok(())
}}
async fn place(pool: &PgPool, orders: &[Order]) -> sqlx::Result<()> {{
    for order in orders {{
        {first}
        {then}
    }}
    Ok(())
}}
"
        )
    };
    let first = "let id: i64 = sqlx::query_scalar(\"insert into orders (buyer) values ($1) returning id\")
            .bind(order.buyer).fetch_one(pool).await?;";
    let line = "sqlx::query(\"insert into lines (order_id) values ($1)\").bind(id).execute(pool).await?;";
    let bound = io("id-bound-again", &orders(first, line));
    assert!(!bound.contains(&8), "{bound:?}");
    let helped = io("id-given-to-a-helper", &orders(first, "add_line(pool, id, &order.note).await?;"));
    assert!(!helped.contains(&8), "{helped:?}");
    assert_eq!(io("id-only-logged-still", &orders(first, "tracing::debug!(id, \"placed\");")), vec![8]);
}

#[test]
fn a_lookup_helper_that_builds_its_error_with_a_function_is_reported() {
    let find = |missing: &str| {
        format!(
            "
use diesel::prelude::*;
fn not_found(name: &str) -> Error {{ Error::NotFound(name.to_string()) }}
fn find_type(conn: &mut PgConnection, name: &str) -> anyhow::Result<Type> {{
    let known = types::table.filter(types::name.eq(name)).first::<Type>(conn).optional()?;
    {missing}
}}
fn load(conn: &mut PgConnection, names: &[String]) -> anyhow::Result<Vec<Type>> {{
    let mut found = Vec::new();
    for name in names {{
        found.push(find_type(conn, name)?);
    }}
    Ok(found)
}}
"
        )
    };
    for (name, missing) in [
        ("error-by-ok-or-else", "known.ok_or_else(|| not_found(name).into())"),
        ("error-in-a-match", "match known { Some(found) => Ok(found), None => Err(not_found(name).into()) }"),
    ] {
        assert_eq!(io(name, &find(missing)).len(), 1, "{name}");
    }
}
