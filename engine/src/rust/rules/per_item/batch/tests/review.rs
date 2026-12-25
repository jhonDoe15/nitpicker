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
        (
            "id-assigned-at-once",
            "user.group_id = add_group(pool, &user.name).await?;",
        ),
        (
            "id-assigned-later",
            "let id = add_group(pool, &user.name).await?;\n        user.group_id = id;",
        ),
        (
            "id-wrapped",
            "user.group_id = Some(add_group(pool, &user.name).await?);",
        ),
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
    let helped = io(
        "id-given-to-a-helper",
        &orders(first, "add_line(pool, id, &order.note).await?;"),
    );
    assert!(!helped.contains(&8), "{helped:?}");
    assert_eq!(
        io(
            "id-only-logged-still",
            &orders(first, "tracing::debug!(id, \"placed\");")
        ),
        vec![8]
    );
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
        (
            "error-in-a-match",
            "match known { Some(found) => Ok(found), None => Err(not_found(name).into()) }",
        ),
    ] {
        assert_eq!(io(name, &find(missing)).len(), 1, "{name}");
    }
}

#[test]
fn an_insert_into_a_table_that_the_pass_reads_itself_is_left() {
    let publish = |read: &str, helper: &str| {
        format!(
            "
{helper}
async fn renumber(pool: &PgPool, docs: &[Doc]) -> sqlx::Result<()> {{
    for doc in docs {{
        let last: i64 = sqlx::query_scalar(\"select coalesce(max(number), 0) from {read} where doc = $1\")
            .bind(doc.id).fetch_one(pool).await?;
        sqlx::query(\"insert into revisions (doc, number) values ($1, $2)\")
            .bind(doc.id).bind(last + 1).execute(pool).await?;
    }}
    Ok(())
}}
"
        )
    };
    assert_eq!(io("reads-what-it-adds", &publish("revisions", "")), Vec::<usize>::new());
    assert_eq!(io("reads-another-table", &publish("drafts", "")).len(), 2);
    let helper = "
async fn add(pool: &PgPool, doc: i64) -> sqlx::Result<()> {
    sqlx::query(\"insert into revisions (doc) values ($1)\").bind(doc).execute(pool).await?;
    Ok(())
}
";
    let through = format!(
        "{helper}
async fn renumber(pool: &PgPool, docs: &[i64]) -> sqlx::Result<()> {{
    for doc in docs {{
        let n: i64 = sqlx::query_scalar(\"select count(*) from revisions where doc = $1\")
            .bind(doc).fetch_one(pool).await?;
        add(pool, *doc).await?;
    }}
    Ok(())
}}
"
    );
    assert_eq!(io("adds-through-a-helper", &through), Vec::<usize>::new());
}

#[test]
fn a_new_id_in_the_rows_of_the_same_pass_is_left_however_it_is_written() {
    let place = |then: &str| {
        format!(
            "
async fn place(pool: &PgPool, orders: &[Order]) -> sqlx::Result<()> {{
    for order in orders {{
        let id: i64 = sqlx::query_scalar(\"insert into orders (buyer) values ($1) returning id\")
            .bind(order.buyer).fetch_one(pool).await?;
        {then}
    }}
    Ok(())
}}
"
        )
    };
    let checked = "sqlx::query!(\"insert into lines (order_id) values ($1)\", KEY).execute(pool).await?;";
    let nested = concat!(
        "for line in &order.lines {\n            sqlx::query(\"insert into lines (order_id, body) values ($1, $2)\")",
        "\n                .bind(KEY).bind(line).execute(pool).await?;\n        }"
    );
    let values = "diesel::insert_into(lines::table).values(&Line { order_id: KEY }).execute(conn)?;";
    for (name, then) in [
        ("checked-query", checked),
        ("inner-loop", nested),
        ("struct-of-values", values),
    ] {
        assert!(!io(name, &place(&then.replace("KEY", "id"))).contains(&4), "{name}");
        assert!(
            io(&format!("{name}-own"), &place(&then.replace("KEY", "order.buyer"))).contains(&4),
            "{name} control"
        );
    }
}

#[test]
fn a_new_id_taken_from_the_returned_row_is_followed() {
    let place = |take: &str| {
        format!(
            "
async fn place(pool: &PgPool, orders: &[Order]) -> sqlx::Result<()> {{
    for order in orders {{
        let row = sqlx::query(\"insert into orders (buyer) values ($1) returning id\")
            .bind(order.buyer).fetch_one(pool).await?;
        {take}
        sqlx::query(\"insert into lines (order_id) values ($1)\").bind(id).execute(pool).await?;
    }}
    Ok(())
}}
"
        )
    };
    for (name, take) in [
        ("row-get", "let id: i64 = row.get(\"id\");"),
        ("row-try-get", "let id = row.try_get::<i64, _>(\"id\")?;"),
        ("row-field", "let id = row.id;"),
    ] {
        assert!(!io(name, &place(take)).contains(&4), "{name}");
    }
    assert!(io("row-unused", &place("let id = order.buyer;")).contains(&4));
}

#[test]
fn a_loop_that_queries_for_the_one_row_it_looks_for_is_left() {
    let search = |body: &str| {
        format!(
            "
async fn open(pool: &PgPool, folders: &[Folder], wanted: &str, owner: i64) -> sqlx::Result<()> {{
    for folder in folders {{
        {body}
    }}
    Ok(())
}}
"
        )
    };
    let touch = "sqlx::query(\"update folders set seen = now() where id = $1\").bind(folder.id).execute(pool).await?;";
    let skipped = format!("if folder.name != wanted {{\n            continue;\n        }}\n        {touch}");
    assert_eq!(io("one-by-name", &search(&skipped)), Vec::<usize>::new());
    let guarded = format!("if folder.id == owner {{\n            {touch}\n        }}");
    assert_eq!(io("one-by-id", &search(&guarded)), Vec::<usize>::new());
    let many = format!("if folder.owner_id != owner {{\n            continue;\n        }}\n        {touch}");
    assert_eq!(io("many-by-owner", &search(&many)).len(), 1);
}
