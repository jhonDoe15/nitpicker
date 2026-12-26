use super::{LIBRARIES, io};
use crate::rust::rules::per_item::io::IoInLoop;
use crate::rust::rules::per_item::tests::run;

const OWNER: &str = "
async fn owner_of(pool: &PgPool, external: &str) -> sqlx::Result<Option<i64>> {
    sqlx::query_scalar(\"select user_id from identities where external_id = $1\")
        .bind(external).fetch_optional(pool).await
}
";

const LINK: &str = "
        sqlx::query(\"insert into identities (user_id, external_id) values ($1, $2) on conflict do nothing\")
            .bind(user.id).bind(&user.external).execute(pool).await?;";

fn link_users(owner: &str, before: &str) -> String {
    format!(
        "{owner}
async fn link(pool: &PgPool, users: &[User]) -> anyhow::Result<()> {{
    for user in users {{{before}{LINK}
    }}
    Ok(())
}}
"
    )
}

fn reported(name: &str, text: &str) -> usize {
    io(name, text).len()
}

#[test]
fn a_write_to_a_table_that_a_helper_of_the_same_pass_reads_is_left() {
    let checked = "
        let owner = owner_of(pool, &user.external).await?;
        anyhow::ensure!(owner.is_none_or(|owner| owner == user.id), \"taken\");";
    let lines = io("write-after-helper-read", &link_users(OWNER, checked));
    assert_eq!(
        lines,
        Vec::<usize>::new(),
        "the second pass must see the row that the first one wrote"
    );
}

#[test]
fn a_write_beside_a_helper_that_reads_another_table_is_reported() {
    let owner = OWNER.replace("identities", "blocked");
    let checked = "
        let blocked = owner_of(pool, &user.external).await?;
        tracing::debug!(?blocked, \"checked\");";
    assert_eq!(reported("write-beside-other-read", &link_users(&owner, checked)), 2);
}

#[test]
fn a_write_to_a_table_that_a_repository_method_of_the_same_pass_reads_is_left() {
    let text = "
impl Identities {
    async fn owner_of(&self, external: &str) -> sqlx::Result<Option<i64>> {
        sqlx::query_scalar(\"select user_id from identities where external_id = $1\")
        .bind(external).fetch_optional(&self.pool).await
    }
    async fn add(&self, user: &User) -> sqlx::Result<()> {
        sqlx::query(\"insert into identities (user_id, external_id) values ($1, $2)\")
            .bind(user.id).bind(&user.external).execute(&self.pool).await?;
        Ok(())
    }
    async fn link(&self, users: &[User]) -> anyhow::Result<()> {
        for user in users {
            let owner = self.owner_of(&user.external).await?;
            tracing::debug!(?owner, \"found\");
            self.add(user).await?;
        }
        Ok(())
    }
}
";
    assert_eq!(io("methods-share-a-table", text), Vec::<usize>::new());
}

const FIND: &str = "
fn find_type(conn: &mut PgConnection, name: &str) -> anyhow::Result<Type> {
    let known = types::table.filter(types::name.eq(name)).first::<Type>(conn).optional()?;
    match known {
        Some(found) => Ok(found),
        None => MISSING,
    }
}
fn load(conn: &mut PgConnection, names: &[String]) -> anyhow::Result<Vec<Type>> {
    let mut out = Vec::new();
    for name in names {
        out.push(find_type(conn, name)?);
    }
    Ok(out)
}
";

fn find(missing: &str, more: &str) -> String {
    format!("use diesel::prelude::*;\n{}\n{more}", FIND.replace("MISSING", missing))
}

#[test]
fn a_lookup_helper_that_fetches_a_missing_row_elsewhere_is_left() {
    let remote = "fn fetch_remote(name: &str) -> anyhow::Result<Type> { Ok(AGENT.get(name).call()?.into_json()?) }";
    assert_eq!(reported("fetches-a-miss", &find("fetch_remote(name)", remote)), 0);
    assert_eq!(
        reported("fetches-a-miss-by-method", &find("REGISTRY.resolve(name)", "")),
        0
    );
}

#[test]
fn a_lookup_helper_that_only_turns_a_missing_row_into_an_error_or_a_default_is_reported() {
    for (name, missing) in [
        ("miss-fails", "Err(anyhow::anyhow!(\"no type {name}\"))"),
        (
            "miss-is-an-error-value",
            "Err(Error::NotFound(name.to_string()).into())",
        ),
        ("miss-has-a-default", "Ok(Type::default())"),
    ] {
        assert_eq!(reported(name, &find(missing, "")), 1, "{name}");
    }
}

#[test]
fn a_lazy_search_that_stops_at_the_first_match_is_left() {
    let search = |end: &str| {
        format!(
            "use diesel::prelude::*;
fn one(conn: &mut PgConnection, id: i64) -> QueryResult<User> {{ users::table.find(id).first::<User>(conn) }}
fn search(conn: &mut PgConnection, ids: &[i64]) -> Answer {{
    ids.iter().filter_map(|id| one(conn, *id).ok()){end}
}}
"
        )
    };
    for (name, end) in [
        ("any", ".any(|user| user.admin)"),
        ("find", ".find(|user| user.admin)"),
        ("next", ".next()"),
        ("take-while", ".take_while(|user| user.admin).collect()"),
    ] {
        assert_eq!(reported(name, &search(end)), 0, "{name}");
    }
    assert_eq!(reported("collect", &search(".collect::<Vec<User>>()")), 1);
}

#[test]
fn an_insert_whose_new_id_is_kept_with_its_item_is_left() {
    let insert = |after: &str| {
        format!(
            "
async fn copy(pool: &PgPool, folders: &[Folder]) -> sqlx::Result<HashMap<i64, i64>> {{
    let mut new_ids = HashMap::new();
    for folder in folders {{
        let id: i64 = sqlx::query_scalar(\"insert into folders (name) values ($1) returning id\")
            .bind(&folder.name).fetch_one(pool).await?;
        {after}
    }}
    Ok(new_ids)
}}
"
        )
    };
    let kept = "new_ids.insert(folder.id, id);";
    assert_eq!(
        reported("id-of-the-old-row", &insert(kept)),
        0,
        "rows of one insert come back in no fixed order"
    );
    assert_eq!(reported("pair", &insert("pairs.push((folder.id, id));")), 0);
    assert_eq!(
        reported("id-only-logged", &insert("tracing::debug!(id, \"added\");")),
        1
    );
}

#[test]
fn inserts_that_keep_the_order_of_their_rows_are_left() {
    let events = |first: &str, second: &str| {
        format!(
            "
async fn close(pool: &PgPool, orders: &[Order]) -> sqlx::Result<()> {{
    for order in orders {{
        sqlx::query(\"{first}\").bind(order.id).execute(pool).await?;
        sqlx::query(\"{second}\").bind(order.id).execute(pool).await?;
    }}
    Ok(())
}}
"
        )
    };
    let paid = "insert into events (order_id, kind) values ($1, 'paid')";
    let closed = "insert into events (order_id, kind) values ($1, 'closed')";
    let audit = "insert into audit (order_id) values ($1)";
    assert_eq!(reported("one-event-table", &events(paid, closed)), 0);
    assert_eq!(reported("two-tables", &events(paid, audit)), 2);
}

#[test]
fn an_insert_that_reads_the_moment_it_runs_is_left() {
    let text = |now: &str| {
        format!(
            "
async fn add(tx: &mut Transaction, lines: &[String]) -> sqlx::Result<()> {{
    for line in lines {{
        sqlx::query(\"insert into lines (body, at) values ($1, {now})\").bind(line).execute(&mut *tx).await?;
    }}
    Ok(())
}}
"
        )
    };
    assert_eq!(reported("clock", &text("clock_timestamp()")), 0);
    assert_eq!(reported("now", &text("now()")), 1);
}

const LOAD: &str = "
pub async fn load(pool: &PgPool, names: &[&str]) -> sqlx::Result<Vec<Row>> {
    let mut out = Vec::new();
    for name in names {
        out.push(sqlx::query_as(\"select * from flags where name = $1\").bind(name).fetch_one(pool).await?);
    }
    Ok(out)
}
";

fn load_from(name: &str, path: &str, caller: &str) -> usize {
    let sources = [("src/lib.rs", "mod caller;\n"), (path, LOAD), ("src/caller.rs", caller)];
    run(&IoInLoop::default(), name, LIBRARIES, &sources).len()
}

#[test]
fn a_helper_for_tests_that_lives_outside_the_test_folders_is_left() {
    let caller = "pub async fn all(pool: &PgPool, names: &[&str]) { crate::flags::load(pool, names).await; }";
    for (name, path) in [
        ("utils", "src/test_utils.rs"),
        ("testing", "src/testing/flags.rs"),
        ("mock", "src/mocks.rs"),
    ] {
        assert_eq!(load_from(name, path, caller), 0, "{path}");
    }
    assert_eq!(
        load_from("contest", "src/contest.rs", caller),
        1,
        "a word that only contains `test`"
    );
    assert_eq!(load_from("plain", "src/flags.rs", caller), 1);
}

#[test]
fn a_list_that_every_caller_writes_out_is_left() {
    let fixed = "pub async fn all(pool: &PgPool) { crate::flags::load(pool, &[\"beta\", \"dark\"]).await; }";
    assert_eq!(load_from("fixed", "src/flags.rs", fixed), 0);
    let mixed = "
pub async fn all(pool: &PgPool, names: &[&str]) {
    crate::flags::load(pool, &[\"beta\", \"dark\"]).await;
    crate::flags::load(pool, names).await;
}
";
    assert_eq!(load_from("mixed", "src/flags.rs", mixed), 1);
    assert_eq!(load_from("no-caller", "src/flags.rs", "fn other() {}"), 1);
}

#[test]
fn a_realistic_service_reports_only_the_queries_that_one_statement_replaces() {
    let text = "
pub struct Import { pool: PgPool, http: reqwest::Client }

impl Import {
    pub async fn customer(&self, id: i64) -> sqlx::Result<Option<Customer>> {
        sqlx::query_as(\"select * from customers where id = $1\").bind(id).fetch_optional(&self.pool).await
    }

    pub async fn report(&self, orders: &[Order]) -> anyhow::Result<Vec<Line>> {
        let mut lines = Vec::with_capacity(orders.len());
        for order in orders {
            let customer = self.customer(order.customer_id).await?;
            lines.push(Line::new(order, customer));
        }
        Ok(lines)
    }

    pub async fn known(&self, key: &str) -> sqlx::Result<bool> {
        sqlx::query_scalar(\"select true from imported where key = $1\").bind(key).fetch_one(&self.pool).await
    }

    pub async fn import(&self, rows: &[Row]) -> anyhow::Result<usize> {
        let mut added = 0;
        for row in rows {
            let known = self.known(&row.key).await?;
            added += usize::from(!known);
            sqlx::query(\"insert into imported (key) values ($1) on conflict do nothing\")
                .bind(&row.key).execute(&self.pool).await?;
        }
        Ok(added)
    }

    pub async fn price(&self, sku: &str) -> anyhow::Result<Price> {
        let known = sqlx::query_as(\"select * from prices where sku = $1\").bind(sku).fetch_optional(&self.pool).await?;
        match known {
            Some(price) => Ok(price),
            None => self.price_of_supplier(sku).await,
        }
    }

    pub async fn prices(&self, skus: &[String]) -> anyhow::Result<Vec<Price>> {
        let mut prices = Vec::new();
        for sku in skus {
            prices.push(self.price(sku).await?);
        }
        Ok(prices)
    }

    async fn price_of_supplier(&self, sku: &str) -> anyhow::Result<Price> {
        Ok(self.http.get(sku).send().await?.json().await?)
    }
}
";
    assert_eq!(io("import", text), vec![12]);
}
