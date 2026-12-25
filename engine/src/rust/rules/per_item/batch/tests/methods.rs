use super::{LIBRARIES, io, io_with};

const STORE: &str = "
pub struct Customers { pool: PgPool }
impl Customers {
    pub async fn name(&self, id: i64) -> Result<String> {
        sqlx::query_scalar(\"SELECT name FROM customers WHERE id = $1\").bind(id).fetch_one(&self.pool).await
    }
}
";

fn stored(name: &str, rest: &str) -> Vec<usize> {
    let lines = STORE.lines().count();
    io(name, &format!("{STORE}{rest}"))
        .into_iter()
        .map(|line| line - lines)
        .collect()
}

#[test]
fn a_method_of_a_repository() {
    let read = "async fn all(customers: &Customers, ids: &[i64]) -> Result<()> { for id in ids { \
        out.push(format!(\"{}\", customers.name(*id).await?)); } Ok(()) }\n";
    assert_eq!(stored("repository", read), vec![1]);
    let once = "async fn one(customers: &Customers, id: i64) -> Result<String> { customers.name(id).await }\n";
    assert_eq!(stored("repository-once", once), Vec::<usize>::new());
    let same = "async fn all(customers: &Customers, ids: &[i64], at: i64) -> Result<()> { for id in ids { \
        customers.name(at).await?; } Ok(()) }\n";
    assert_eq!(stored("repository-same", same), Vec::<usize>::new());
    let shards = "async fn all(shards: &[Customers], at: i64) -> Result<()> { for shard in shards { \
        shard.name(at).await?; } Ok(()) }\n";
    assert_eq!(stored("repository-shards", shards), Vec::<usize>::new());
    let own = "async fn all(sites: &[Site], open: &Open) -> Result<()> { for site in sites { \
        let customers: &Customers = open.of(&site.name); customers.name(site.owner).await?; } Ok(()) }\n";
    assert_eq!(stored("repository-own", own), Vec::<usize>::new());
    let shared = "async fn all(sites: &[Site], open: &Open) -> Result<()> { for site in sites { \
        let customers: &Customers = open.of(1); customers.name(site.owner).await?; } Ok(()) }\n";
    assert_eq!(stored("repository-shared", shared), vec![1]);
    let unknown = "async fn all(ids: &[i64]) -> Result<()> { let customers = open(); for id in ids { \
        customers.name(*id).await?; } Ok(()) }\n";
    assert_eq!(stored("repository-unknown", unknown), Vec::<usize>::new());
}

#[test]
fn a_service_that_calls_a_repository() {
    let service = "struct Names { customers: Arc<Customers> }
impl Names {
    async fn shown(&self, id: i64) -> Result<String> { let name = self.customers.name(id).await?; \
        Ok(name.trim().to_string()) }
    async fn cached(&self, id: i64) -> Result<String> { if let Some(name) = self.cache.get(&id) { return Ok(name); } \
        self.customers.name(id).await }
}
";
    let shown = "async fn all(names: &Names, ids: &[i64]) -> Result<()> { for id in ids { names.shown(*id).await?; } \
        Ok(()) }\n";
    assert_eq!(stored("service", &format!("{service}{shown}")), vec![6]);
    let cached = shown.replace("names.shown", "names.cached");
    assert_eq!(
        stored("service-cached", &format!("{service}{cached}")),
        Vec::<usize>::new()
    );
}

#[test]
fn a_repository_behind_a_trait() {
    let store = "
#[async_trait]
pub trait Names { async fn label(&self, id: i64) -> Result<String>; }
#[async_trait]
impl Names for Customers {
    async fn label(&self, id: i64) -> Result<String> {
        sqlx::query_scalar(\"SELECT name FROM customers WHERE id = $1\").bind(id).fetch_one(&self.pool).await
    }
}
async fn all(names: &dyn Names, ids: &[i64]) -> Result<()> { for id in ids { names.label(*id).await?; } Ok(()) }
";
    assert_eq!(stored("trait", store), vec![10]);
    let two = format!(
        "{store}struct Memory;\n#[async_trait]\nimpl Names for Memory {{ async fn label(&self, id: i64) -> \
            Result<String> {{ Ok(self.0[&id].clone()) }} }}\n"
    );
    assert_eq!(stored("trait-two", &two), Vec::<usize>::new());
}

#[test]
fn a_tree_that_loads_its_children_one_by_one() {
    let tree = "
async fn load(pool: &PgPool, id: i64) -> Result<Node> {
    let ids: Vec<i64> = sqlx::query_scalar(\"SELECT id FROM categories WHERE parent_id = \
        $1\").bind(id).fetch_all(pool).await?;
    let mut children = Vec::new();
    for child in ids {
        children.push(Box::pin(load(pool, child)).await?);
    }
    Ok(Node { id, children })
}
";
    assert_eq!(io("tree", tree), vec![6]);
    let level = "
async fn load(pool: &PgPool, ids: Vec<i64>) -> Result<()> {
    let next: Vec<i64> = sqlx::query_scalar(\"SELECT id FROM categories WHERE parent_id = \
        ANY($1)\").bind(&ids).fetch_all(pool).await?;
    if next.is_empty() { return Ok(()); }
    Box::pin(load(pool, next)).await
}
";
    assert_eq!(io("tree-level", level), Vec::<usize>::new());
    let memory =
        "fn walk(id: i64, all: &[Node]) { for child in all { if child.parent == id { walk(child.id, all); } } }\n";
    assert_eq!(io("tree-memory", memory), Vec::<usize>::new());
}

#[test]
fn rows_and_iterators_that_are_pulled_one_by_one() {
    let query = "sqlx::query_scalar(\"SELECT name FROM customers WHERE id = $1\").bind(id).fetch_one(pool).await?;";
    let body = |before: &str, next: &str| {
        format!(
            "async fn all(pool: &PgPool, ids: &[i64]) -> Result<()> {{ {before} while let Some(id) = {next} {{ \
                {query} }} Ok(()) }}\n"
        )
    };
    let rows = "let mut rows = sqlx::query_scalar(\"SELECT customer_id FROM orders\").fetch(pool);";
    let iterated = "let mut left = ids.iter();";
    let streamed = "let mut left = futures::stream::iter(ids);";
    for (name, before, next) in [
        ("pulled-rows", rows, "rows.try_next().await?"),
        ("pulled-iter", iterated, "left.next()"),
        ("pulled-stream", streamed, "left.next().await"),
    ] {
        assert_eq!(io(name, &body(before, next)), vec![1], "{name}");
    }
    for (name, before, next) in [
        (
            "pulled-events",
            "let mut left = client.subscribe().await?;",
            "left.next().await",
        ),
        ("pulled-queue", "let mut left = ids.to_vec();", "left.pop()"),
        ("pulled-channel", "let mut left = channel(1).1;", "left.recv().await"),
        (
            "pulled-chunks",
            "let mut left = ids.chunks(100).into_iter();",
            "left.next()",
        ),
        (
            "pulled-socket",
            "let (send, mut left) = socket.split();",
            "left.next().await",
        ),
    ] {
        assert_eq!(io(name, &body(before, next)), Vec::<usize>::new(), "{name}");
    }
}

#[test]
fn a_stream_with_a_query_per_item() {
    let status = "async fn status(pool: &PgPool, id: i64) -> Result<String> { sqlx::query_scalar(\"SELECT status FROM \
        orders WHERE id = $1\").bind(id).fetch_one(pool).await }\n";
    let query = "sqlx::query_scalar(\"SELECT status FROM orders WHERE id = $1\").bind(id).fetch_one(pool).await";
    let of = |body: &str| {
        format!(
            "use futures::stream;\nasync fn all(pool: &PgPool, ids: Vec<i64>) -> Result<Vec<String>> {{ \
                {body}.try_collect().await }}\n{status}"
        )
    };
    for (name, body) in [
        ("then", format!("stream::iter(ids).then(|id| async move {{ {query} }})")),
        (
            "buffered",
            "stream::iter(ids).map(|id| status(pool, id)).buffered(8)".to_string(),
        ),
        (
            "rows",
            format!(
                "sqlx::query_scalar(\"SELECT id FROM orders\").fetch(pool).and_then(|id| async move {{ {query} }})"
            ),
        ),
    ] {
        assert_eq!(io(&format!("stream-{name}"), &of(&body)), vec![2], "{name}");
    }
    for (name, body) in [
        (
            "chunks",
            "stream::iter(ids.chunks(50)).map(|id| status(pool, id)).buffered(8)",
        ),
        ("known", "stream::iter([1, 2]).map(|id| status(pool, id)).buffered(8)"),
        ("events", "client.events().map(|id| status(pool, id)).buffered(8)"),
        ("pure", "stream::iter(ids).map(|id| label(id))"),
    ] {
        assert_eq!(io(&format!("stream-{name}"), &of(body)), Vec::<usize>::new(), "{name}");
    }
}

#[test]
fn a_sea_orm_query_per_item() {
    let library = "sea-orm = \"1\"\n";
    let of = |body: &str| {
        format!(
            "async fn all(db: &DatabaseConnection, ids: &[i64], rows: Vec<order::ActiveModel>) -> Result<(), DbErr> \
                {{ {body} Ok(()) }}\n"
        )
    };
    for (name, body) in [
        (
            "find",
            "for id in ids { order::Entity::find_by_id(*id).one(db).await?; }",
        ),
        (
            "filter",
            "for id in ids { Order::find().filter(order::Column::Owner.eq(*id)).all(db).await?; }",
        ),
        (
            "delete",
            "for id in ids { order::Entity::delete_by_id(*id).exec(db).await?; }",
        ),
        ("insert", "for row in rows { row.insert(db).await?; }"),
    ] {
        assert_eq!(io_with(&format!("orm-{name}"), library, &of(body)), vec![1], "{name}");
    }
    for (name, body) in [
        (
            "is-in",
            "order::Entity::find().filter(order::Column::Id.is_in(ids.to_vec())).all(db).await?;",
        ),
        (
            "newest",
            "for id in ids { \
                Order::find().filter(order::Column::Owner.eq(*id)).order_by_desc(order::Column::At).one(db).await?; }",
        ),
        (
            "range",
            "for id in ids { Order::find().filter(order::Column::Id.gt(*id)).all(db).await?; }",
        ),
        (
            "last-id",
            "for row in rows { let done = Order::insert(row).exec(db).await?; out.push(done.last_insert_id); }",
        ),
        (
            "either",
            "for id in ids { Order::find().filter(Condition::any().add(order::Column::Owner.eq(*id))\
                .add(order::Column::Payer.eq(*id))).all(db).await?; }",
        ),
        ("update", "for row in rows { row.update(db).await?; }"),
        ("set", "for id in ids { seen.insert(id); }"),
    ] {
        assert_eq!(
            io_with(&format!("orm-{name}"), library, &of(body)),
            Vec::<usize>::new(),
            "{name}"
        );
    }
}

#[test]
fn a_redis_command_per_key() {
    let library = "redis = \"0.27\"\n";
    let of = |kind: &str, body: &str| {
        format!(
            "use redis::aio::MultiplexedConnection;\nasync fn all(conn: &mut {kind}, keys: &[String]) -> R {{ {body} \
                Ok(()) }}\n"
        )
    };
    let one = "MultiplexedConnection";
    for (name, body) in [
        ("get", "for key in keys { out.push(conn.get(key).await?); }"),
        ("set", "for key in keys { conn.set(key, 1).await?; }"),
        ("del", "for key in keys { conn.del(key).await?; }"),
    ] {
        assert_eq!(
            io_with(&format!("redis-{name}"), library, &of(one, body)),
            vec![2],
            "{name}"
        );
    }
    let get = "for key in keys { out.push(conn.get(key).await?); }";
    for (name, kind, body) in [
        ("mget", one, "conn.mget(keys).await?;"),
        ("cluster", "redis::cluster_async::ClusterConnection", get),
        (
            "map",
            "std::collections::HashMap<String, u8>",
            "for key in keys { conn.get(key); }",
        ),
        ("ttl", one, "for key in keys { conn.set_ex(key, 1, 60).await?; }"),
    ] {
        assert_eq!(
            io_with(&format!("redis-{name}"), library, &of(kind, body)),
            Vec::<usize>::new(),
            "{name}"
        );
    }
}

#[test]
fn a_write_after_a_failure_that_skips_the_item_is_left() {
    let of = |failed: &str| {
        format!(
            "struct Files;\nimpl Files {{ async fn drop(&self, pool: &PgPool, id: i64) -> Result<()> {{ \
                sqlx::query(\"DELETE FROM files WHERE id = $1\").bind(id).execute(pool).await?; Ok(()) }} }}\n\
                async fn all(pool: &PgPool, files: &Files, ids: &[i64]) -> Result<()> {{ for id in ids {{ {failed}\
                sqlx::query(\"DELETE FROM pending WHERE id = $1\").bind(id).execute(pool).await?; }} Ok(()) }}\n"
        )
    };
    let skipped = of("if let Err(e) = files.drop(pool, *id).await { warn(e); continue; } ");
    assert_eq!(io_with("skipped", LIBRARIES, &skipped), Vec::<usize>::new());
    assert_eq!(
        io_with("not-skipped", LIBRARIES, &of("files.drop(pool, *id).await?; ")).len(),
        2
    );
}

#[test]
fn an_update_with_a_value_per_row_is_left() {
    let source = "async fn all(pool: &PgPool, rows: &[(i64, i32)]) -> Result<()> { for (id, at) in rows { \
        sqlx::query(\"UPDATE cards SET position = $1 WHERE id = $2\").bind(at).bind(id).execute(pool).await?; } \
        Ok(()) }\n";
    assert_eq!(io_with("update-row", LIBRARIES, source), Vec::<usize>::new());
}
