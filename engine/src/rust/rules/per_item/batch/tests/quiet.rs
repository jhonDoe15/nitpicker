use super::io;

fn found(name: &str, before: &str, body: &str) -> usize {
    let text = format!(
        "{before}\nasync fn all(pool: &P, ids: &[i64], mailer: &Mailer, at: i64) -> Result<()> {{\n{body}\nOk(())\n}}\n"
    );
    io(name, &text).len()
}

fn silent(name: &str, before: &str, body: &str) {
    assert_eq!(found(name, before, body), 0, "{name}: {body}");
}

const READ: &str = "sqlx::query(\"select * from users where id = $1\").bind(id).fetch_one(pool).await?;";
const SEEN: &str = "diesel::insert_into(seen::table).values(seen::id.eq(id)).execute(conn)?;";
const ADD: &str = "sqlx::query(\"insert into seen (id) values ($1)\").bind(id).execute(pool).await?;";

#[test]
fn the_plain_form_of_every_case_here_is_reported() {
    let helper = format!("async fn load(pool: &P, id: i64) -> Result<()> {{ {READ} Ok(()) }}");
    let diesel = "for id in ids { posts::table.filter(author.eq(id)).load::<Post>(conn)?; }";
    assert_eq!(found("read", "", &format!("for id in ids {{ {READ} }}")), 1);
    assert_eq!(found("add", "", &format!("for id in ids {{ {ADD} }}")), 1);
    assert_eq!(found("load", &helper, "for id in ids { load(pool, *id).await?; }"), 1);
    assert_eq!(found("diesel", "use diesel::prelude::*;", diesel), 1);
}

#[test]
fn a_loop_that_is_not_one_query_per_item_is_left() {
    for (name, body) in [
        ("chunks", format!("for id in ids.chunks(100) {{ {ADD} }}")),
        ("retry", format!("for attempt in 0..3 {{ let id = next(); {READ} }}")),
        ("literal", format!("for id in [1, 2] {{ {READ} }}")),
        ("constant", format!("for id in KNOWN {{ {READ} }}")),
        ("capped", format!("for id in ids.iter().take(5) {{ {READ} }}")),
        (
            "array",
            format!("let few: [i64; 4] = first(ids); for id in few {{ {READ} }}"),
        ),
        ("while", format!("while let Some(id) = next() {{ {READ} }}")),
        ("first", format!("for id in ids {{ {READ} break; }}")),
        ("sleep", format!("for id in ids {{ {ADD} std::thread::sleep(PAUSE); }}")),
        (
            "spawn",
            format!("for id in ids {{ tokio::spawn(async move {{ {READ} }}); }}"),
        ),
        (
            "transaction",
            format!("for id in ids {{ let tx = pool.begin()?; {ADD} tx.commit()?; }}"),
        ),
        (
            "pools",
            format!("for pool in ids {{ {} }}", READ.replace("id)", "pool.id)")),
        ),
        ("same", format!("for other in ids {{ {} }}", READ.replace("id)", "at)"))),
    ] {
        silent(name, "", &body);
    }
}

#[test]
fn a_statement_without_a_known_batched_form_is_left() {
    for (name, sql) in [
        ("ddl", "create index a on b (c)"),
        (
            "introspection",
            "select * from information_schema.columns where table_name = $1",
        ),
        ("lock", "select * from jobs where id = $1 for update skip locked"),
        ("advisory", "select pg_advisory_xact_lock(1) from locks where id = $1"),
        (
            "newest",
            "select * from posts where author = $1 order by id desc limit 1",
        ),
        ("range", "select * from posts where at > $1 and author = $1"),
        ("unequal", "delete from members where team != $1"),
        ("negated", "delete from members where not (team = $1)"),
        (
            "search",
            "select * from docs where org = $1 and body @@ plainto_tsquery($1)",
        ),
        ("counted", "update totals set n = n + 1 where id = $1"),
        ("copied", "insert into a select * from b where id = $1"),
        ("different", "update users set name = $1 where id = $1"),
        ("several", "insert into a values ($1); delete from b where id = $1"),
        ("batched", "select * from users where id = any($1)"),
    ] {
        let run = format!("for id in ids {{ sqlx::query(\"{sql}\").bind(id).execute(pool).await?; }}");
        silent(name, "", &run);
    }
    silent(
        "written",
        "",
        "for sql in statements { sqlx::query(sql).bind(at).execute(pool).await?; }",
    );
}

#[test]
fn diesel_statements_without_a_batched_form_are_left() {
    for (name, query) in [
        (
            "set",
            "diesel::update(users::table.find(id)).set(name.eq(id)).execute(conn)?;",
        ),
        (
            "newest",
            "posts::table.filter(author.eq(id)).order(at.desc()).first::<Post>(conn)?;",
        ),
        (
            "range",
            "posts::table.filter(at.gt(id)).filter(author.eq(id)).load::<Post>(conn)?;",
        ),
        ("locked", "jobs::table.find(id).for_update().first::<Job>(conn)?;"),
        ("table", "diesel::delete(id).execute(conn)?;"),
        (
            "unequal",
            "diesel::delete(users::table.filter(org.eq(1)).filter(users::id.ne(id))).execute(conn)?;",
        ),
        (
            "either",
            "users::table.filter(org.eq(1)).or_filter(users::id.eq(id)).load::<User>(conn)?;",
        ),
        (
            "upsert",
            "diesel::insert_into(a::table).values(b.eq(id)).on_conflict(b).do_update().set(c).execute(conn)?;",
        ),
        (
            "marker",
            "diesel::insert_into(cursors::table).values(at.eq(id)).execute(conn)?;",
        ),
        ("raw", "diesel::sql_query(id).execute(conn)?;"),
    ] {
        silent(name, "use diesel::prelude::*;", &format!("for id in ids {{ {query} }}"));
    }
}

#[test]
fn a_write_whose_failure_or_moment_matters_per_item_is_left() {
    let write = ADD.trim_end_matches("?;");
    for (name, body) in [
        (
            "logged",
            format!("for id in ids {{ if let Err(e) = {write} {{ warn(e); }} }}"),
        ),
        ("dropped", format!("for id in ids {{ let _ = {write}; }}")),
        ("ok", format!("for id in ids {{ {write}.ok(); }}")),
        ("sent", format!("for id in ids {{ mailer.send(id); {ADD} }}")),
        (
            "called",
            format!("for id in ids {{ service.cancel(id).await?; {ADD} }}"),
        ),
    ] {
        silent(name, "", &body);
    }
}

#[test]
fn one_off_work_and_named_small_lists_are_left() {
    for (name, list) in [
        ("owners", "team.owners"),
        ("admins", "admin_ids"),
        ("settings", "self.settings"),
    ] {
        silent(name, "", &format!("for id in {list} {{ {ADD} }}"));
    }
    let migration = format!("async fn migrate_users(pool: &P, ids: &[i64]) -> R {{ for id in ids {{ {ADD} }} }}");
    silent("migration", &migration, "");
}

#[test]
fn a_query_only_some_items_need_is_left() {
    let end = "sqlx::query(\"update a set b = $1 where c = $1\").bind(id).execute(pool).await?;";
    for (name, body) in [
        (
            "none",
            format!("match known.get(&id) {{ Some(user) => keep(user), None => {{ {READ} }} }}"),
        ),
        (
            "else",
            format!("if let Some(user) = known.get(&id) {{ keep(user); }} else {{ {READ} }}"),
        ),
        ("absent", format!("if !known.contains_key(&id) {{ {READ} }}")),
        (
            "rest",
            format!("match known.get(&id) {{ Some(user) => keep(user), _ => {{ {READ} }} }}"),
        ),
        ("equal", format!("if known.get(&id) == None {{ {READ} }}")),
        (
            "let",
            format!("let Some(user) = known.get(&id) else {{ {READ} continue; }}; keep(user);"),
        ),
        (
            "events",
            format!("match id {{ Event::Start(id) => {{ {ADD} }} Event::End(id) => {{ {end} }} }}"),
        ),
    ] {
        silent(name, "", &format!("for id in ids {{ {body} }}"));
    }
}

#[test]
fn a_loop_whose_passes_build_on_each_other_is_left() {
    let read = "sqlx::query(\"select max(at) from seen where id = $1\").bind(id).fetch_one(pool).await?;";
    let write = "sqlx::query(\"update seen set at = $1 where id = $1\").bind(id).execute(pool).await?;";
    let lock = "sqlx::query(\"select 1 from users where id = $1 for update\").bind(id).fetch_one(pool).await?;";
    silent("written", "", &format!("for id in ids {{ {read} {write} }}"));
    silent("locked", "", &format!("for id in ids {{ {lock} {ADD} }}"));
    assert_eq!(found("apart", "", &format!("for id in ids {{ {READ} {write} }}")), 1);
}

#[test]
fn a_list_that_is_not_known_to_be_data_is_left() {
    for (name, list) in [
        ("made", "Currency::all()"),
        ("field", "self.collectors"),
        ("text", "names.split(',')"),
        ("best", "let best = ids.iter().take(3); best"),
    ] {
        let (before, list) = list.rsplit_once("; ").unwrap_or(("", list));
        silent(name, "", &format!("{before}; for id in {list} {{ {ADD} }}"));
    }
    for (name, list) in [
        ("loaded", "load(pool).await?"),
        ("nested", "at.children"),
        ("local", "ids.to_vec()"),
    ] {
        assert_eq!(
            found(name, "", &format!("let all = {list}; for id in all {{ {ADD} }}")),
            1,
            "{name}"
        );
    }
}

#[test]
fn work_with_a_scope_or_a_schema_of_its_own_is_left() {
    for (name, body) in [
        ("scoped", format!("with_org(id, |conn| {{ {SEEN} Ok(()) }})?;")),
        ("script", format!("conn.batch_execute(sql)?; {SEEN}")),
        ("shown", format!("{ADD} println!(\"{{id}}\");")),
    ] {
        silent(name, "", &format!("for id in ids {{ {body} }}"));
    }
}

#[test]
fn numbers_and_checked_mysql_statements_are_left() {
    silent("slots", "", &format!("for id in 0..at {{ {ADD} }}"));
    let checked = "for id in ids { sqlx::query!(\"delete from a where b = ?\", id).execute(pool).await?; }";
    silent("mysql", "", checked);
}

#[test]
fn a_loop_that_hands_the_item_to_more_than_queries_is_left() {
    let stop = "async fn stop(pool: &P, id: i64) -> R { container(id).kill().await?; Ok(()) }";
    silent(
        "handed",
        stop,
        &format!("for id in ids {{ {READ} stop(pool, id).await?; }}"),
    );
}

#[test]
fn a_helper_that_does_more_than_the_query_is_left() {
    let call = "for id in ids { load(pool, *id).await?; }";
    for (name, body) in [
        ("two", format!("{READ} {ADD}")),
        ("work", format!("let user = {READ} render(user).await?;")),
        (
            "cached",
            format!("if let Some(found) = CACHE.get(id) {{ return found; }} {READ}"),
        ),
        ("once", format!("CELL.get_or_init(|| async {{ {READ} }}).await")),
        ("detached", format!("tokio::spawn(async move {{ {READ} }});")),
        ("transaction", format!("let tx = pool.begin()?; {ADD} tx.commit()?;")),
    ] {
        silent(
            name,
            &format!("async fn load(pool: &P, id: i64) -> Result<()> {{ {body} }}"),
            call,
        );
    }
}

#[test]
fn two_functions_of_one_name_and_a_channel_are_left() {
    let text = "
struct Repo<T>(T);
impl Repo<Pg> {
    async fn one(&self, id: i64) -> R { sqlx::query(\"delete from a where b = $1\").bind(id).execute(p).await }
}
impl Repo<Mem> {
    async fn one(&self, id: i64) -> R { Ok(()) }
    async fn all(&self) -> R { for id in ids { self.one(id).await?; } }
}
";
    assert_eq!(io("twice", text), Vec::<usize>::new());
    silent(
        "channel",
        "",
        "let tx: std::sync::mpsc::Sender<u8> = open(); for job in ids { job.execute(tx)?; }",
    );
}

#[test]
fn an_embedded_database_is_left() {
    silent(
        "sqlite",
        "use sqlx::SqlitePool;",
        &format!("for id in ids {{ {READ} }}"),
    );
}

#[test]
fn a_table_that_differs_per_pass_is_left() {
    let clear = "sqlx::query(&sql).bind(id).execute(pool).await?;";
    let whole = "let table = name(id); let sql = format!(\"delete from {table} where id = $1\");";
    let listed = "let sql = format!(\"delete from {} where id = $1\", id.table);";
    silent("inline", "", &format!("for id in ids {{ {whole} {clear} }}"));
    silent("argument", "", &format!("for id in ids {{ {listed} {clear} }}"));
    let wipe = "async fn wipe(pool: &P, table: &str, id: i64) -> R {
        sqlx::query(&format!(\"delete from {table} where id = $1\")).bind(id).execute(pool).await
    }";
    let named = "let sql = format!(\"delete from {} where id = $1\", id.table); client.execute(&sql, &[id]).await?;";
    silent(
        "postgres",
        "",
        &format!("let client: tokio_postgres::Client = open(); for id in ids {{ {named} }}"),
    );
    silent("handed", wipe, "for id in ids { wipe(pool, id.table, id.key).await?; }");
}

#[test]
fn a_progress_marker_and_a_users_roles_are_left() {
    let mark = "sqlx::query(\"insert into cursors (owner, at) values ($1, $2)\").bind(me).bind(id).execute(pool)";
    silent("marker", "", &format!("for id in ids {{ {mark}.await?; }}"));
    silent(
        "roles",
        "",
        &format!("for role in ids.roles {{ {ADD} }}").replace("bind(id)", "bind(role)"),
    );
}

#[test]
fn a_loop_beside_a_function_that_locks_rows_is_left() {
    let held = "async fn held(pool: &P, id: i64) -> R {
        sqlx::query(\"select a from a where id = $1 for update\").bind(id).fetch_one(pool).await
    }";
    silent(
        "locks",
        held,
        &format!("for id in ids {{ held(pool, id).await?; {ADD} }}"),
    );
}

#[test]
fn a_write_only_some_passes_reach_is_left() {
    let read = READ.replace("users", "seen");
    let known = format!("let known = {read} if known.is_none() {{ {ADD} }}");
    let found = format!("if let Some(at) = seen.iter().find(|at| at == id) {{ out.push(at); continue; }} {ADD}");
    let spent = format!("if id.spent() {{ {ADD} continue; }} out.push(id);");
    for (name, body) in [("known", known), ("found", found), ("spent", spent)] {
        silent(name, "", &format!("for id in ids {{ {body} }}"));
    }
}

#[test]
fn updates_built_per_item_and_shared_locks_are_left() {
    let set = "let mut parts = Vec::new(); parts.push(id.name()); let set = parts.join(\", \");
        let sql = format!(\"update a set {set} where id = $1\"); sqlx::query(&sql).bind(id).execute(pool).await?;";
    let share = READ.replace("$1", "$1 for key share");
    silent("built", "", &format!("for id in ids {{ {set} }}"));
    silent("share", "", &format!("for id in ids {{ {share} }}"));
}

#[test]
fn changes_that_build_on_an_earlier_change_are_left() {
    let clear = "sqlx::query(\"update keys set live = false where owner = $1\").bind(at).execute(pool).await?;";
    let set = "sqlx::query(\"update keys set live = true where id = $1\").bind(id).execute(pool).await?;";
    silent("ordered", "", &format!("for id in ids {{ {clear} {set} }}"));
}

#[test]
fn migration_state_and_a_loop_named_as_the_fallback_are_left() {
    silent(
        "state",
        "",
        &format!("for id in ids {{ {ADD} }}").replace("insert into ", "insert into migration_"),
    );
    let fallback = format!("async fn per_row(pool: &P, ids: &[i64]) -> R {{ for id in ids {{ {ADD} }} Ok(()) }}");
    silent("fallback", &fallback, "");
}

#[test]
fn a_pass_that_needs_the_result_of_the_one_before_is_left() {
    let step = "sqlx::query_scalar(\"select id from folders where parent = $1 and name = $2\")";
    let walk = format!("parent = {step}.bind(parent).bind(id).fetch_one(pool).await?;");
    silent("walk", "", &format!("let mut parent = 0; for id in ids {{ {walk} }}"));
    let child = format!(
        "async fn child(pool: &P, parent: i64, id: i64) -> R {{ {step}.bind(parent).bind(id).fetch_one(pool).await }}"
    );
    silent(
        "helper",
        &child,
        "let mut parent = 0; for id in ids { parent = child(pool, parent, *id).await?; }",
    );
    let add = "let new = sqlx::query_scalar(\"insert into a (b, c) values ($1, $2) returning id\")";
    let chained = format!("{add}.bind(last).bind(id).fetch_one(pool).await?; last = Some(new);");
    silent(
        "chained",
        "",
        &format!("let mut last = None; for id in ids {{ {chained} }}"),
    );
    let counted = ADD.replace("bind(id)", "bind(id).bind(at)");
    assert_eq!(
        found(
            "counted",
            "",
            &format!("let mut at = 0; for id in ids {{ at += 1; {counted} }}")
        ),
        1
    );
}

#[test]
fn a_lookup_of_a_row_the_loop_may_have_just_written_is_left() {
    let create = format!("async fn create(pool: &P, id: i64) -> R {{ {ADD} Ok(()) }}");
    let read = READ.replace("users", "seen");
    let made = format!("let old = {read} if old.n == 0 {{ create(pool, *id).await?; }}");
    silent("created", &create, &format!("for id in ids {{ {made} }}"));
    let both = format!("{create} async fn get(pool: &P, id: i64) -> R {{ {read} Ok(()) }}");
    let pair = "for id in ids { get(pool, *id).await?; create(pool, *id).await?; }";
    assert_eq!(found("pair", &both, pair), 0);
    let counted = format!("let n = seen::table.find(id).first::<S>(conn)?; if n == 0 {{ {SEEN} }}");
    silent("diesel", "", &format!("for id in ids {{ {counted} }}"));
}
