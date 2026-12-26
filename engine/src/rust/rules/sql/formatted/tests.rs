use super::FormattedQuery;
use crate::rust::rules::per_item::tests::{messages, run};

const CRATES: &str = "sqlx = \"0.8\"\ntokio-postgres = \"0.7\"\nrusqlite = \"0.32\"\ndiesel = \"2\"\n";

fn lines(name: &str, dependencies: &str, source: &str) -> Vec<usize> {
    let sources = [("src/lib.rs", "mod a;\n"), ("src/a.rs", source)];
    let name = format!("sql-{name}");
    run(&FormattedQuery, &name, dependencies, &sources)
        .into_iter()
        .map(|(_, line)| line)
        .collect()
}

fn silent(name: &str, source: &str) {
    assert_eq!(lines(name, CRATES, source), Vec::<usize>::new(), "{source}");
}

#[test]
fn reports_text_between_quotes_in_each_library() {
    let source = "
async fn f(pool: &Pool, client: &Client, conn: &Connection, name: &str, word: String) {
    sqlx::query(&format!(\"SELECT * FROM users WHERE name = '{name}'\")).fetch_all(pool).await;
    sqlx::query_as::<_, User>(&format!(\"SELECT * FROM users WHERE name LIKE '%{}%'\", word)).fetch_all(pool).await;
    client.simple_query(&format!(\"CREATE ROLE app PASSWORD '{0}'\", name)).await;
    conn.execute(&format!(\"INSERT INTO t VALUES ('{given}')\", given = name.trim()), []);
    diesel::sql_query(format!(r#\"DELETE FROM \"t\" WHERE a = '{word}'\"#)).execute(conn);
    pool.fetch_one(format!(\"SELECT 1 WHERE a = 'it''s {}'\", &word).as_str()).await;
}
";
    assert_eq!(lines("libraries", CRATES, source), vec![3, 4, 5, 6, 7, 8]);
}

#[test]
fn reports_each_way_to_build_the_text() {
    let source = "
struct Filter { label: String }
impl Filter {
    fn f(&self, conn: &Connection, path: &Path, names: &[String]) {
        let sql = format!(\"SELECT * FROM t WHERE a = '{}'\", self.label);
        conn.prepare(&sql);
        let mut text = String::from(\"SELECT * FROM t WHERE 1 = 1\");
        text.push_str(&format!(\" AND a = '{}'\", self.label));
        conn.query_row(&text, [], read);
        conn.execute(&(\"DELETE FROM t WHERE a = '\".to_string() + &self.label + \"'\"), []);
        conn.execute(&format!(\"VACUUM INTO '{}'\", path.display()), []);
        let mut more = \"UPDATE t SET a = '\".to_string();
        more += &self.label;
        more += \"'\";
        conn.execute_batch(&more);
        let copy = format!(\"{}~\", self.label);
        conn.execute(&format!(\"VACUUM INTO '{copy}'\"), []);
    }
}
";
    assert_eq!(lines("shapes", CRATES, source), vec![5, 8, 10, 11, 13, 17]);
}

#[test]
fn accepts_names_and_values_outside_quotes() {
    silent(
        "places",
        "
fn f(conn: &Connection, table: &str, id: &str, column: String) {
    conn.execute(&format!(\"DELETE FROM {table} WHERE id = {id}\"), []);
    conn.execute(&format!(\"DELETE FROM t WHERE a = 'x' AND \\\"{column}\\\" = 'y' -- it's {id}\\n\"), []);
    conn.execute(&format!(\"SELECT 'a' /* '{id} */ FROM t\"), []);
    conn.execute(\"SELECT * FROM t WHERE a = ?1\", [id]);
    conn.execute(&format!(\"hello '{id}'\"), []);
    log(&format!(\"SELECT '{id}'\"));
}
",
    );
}

#[test]
fn accepts_values_that_hold_no_quote() {
    silent(
        "fixed",
        "
const KEY: &str = \"a\";
fn f(conn: &Connection, id: Uuid, count: i64, name: &str, kind: &'static str, flag: bool) {
    conn.execute(&format!(\"SELECT '{id}', '{count}', '{KEY}', '{kind}'\"), []);
    let written = \"a\";
    let chosen = if flag { \"a\" } else { \"b\" };
    conn.execute(&format!(\"SELECT '{written}', '{chosen}'\"), []);
    for table in [\"a\", \"b\"] { conn.execute(&format!(\"SELECT '{table}'\"), []); }
    let doubled = name.replace('\\'', \"''\");
    conn.execute(&format!(\"SELECT '{doubled}', '{}', '{}'\", name.replace(\"'\", \"''\"), escape_text(name)), []);
    count_of(conn, \"users\");
    count_of(conn, KEY);
}
fn count_of(conn: &Connection, kind: &str) { conn.prepare(&format!(\"SELECT count(*) FROM t WHERE a = '{kind}'\")); }
fn checked(conn: &Connection, name: &str) {
    validate_name(name)?;
    conn.prepare(&format!(\"SELECT count(*) FROM t WHERE a = '{name}'\"));
}
",
    );
}

#[test]
fn accepts_names_of_the_schema_and_made_up_values() {
    silent(
        "schema",
        "
fn f(conn: &Connection, name: &str, table: &str, size: &str, config: &Config) {
    conn.prepare(&format!(\"SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = '{name}'\"));
    conn.prepare(&format!(\"SELECT * FROM information_schema.columns WHERE table_name = '{name}'\"));
    conn.prepare(&format!(\"PRAGMA index_info('{name}')\"));
    conn.prepare(&format!(\"SELECT * FROM jobs WHERE target = '{table}'\"));
    conn.execute(&format!(\"SET LOCAL work_mem = '{size}'\"), []);
    let id = Uuid::new_v4().to_string();
    let secret: String = Alphanumeric.sample_iter(rng()).map(char::from).collect();
    conn.execute(&format!(\"INSERT INTO t VALUES ('{id}', '{secret}')\"), []);
    let vector = written_as_text(&[1.0]);
    conn.execute(&format!(\"UPDATE t SET v = '{vector}', w = '{}'\", config.limits()), []);
    conn.execute(
        &format!(\"ALTER ROLE app PASSWORD '{}'\", Login { password: Uuid::new_v4().to_string() }.password),
        [],
    );
    conn.prepare(&format!(\"SELECT * FROM t WHERE meta #>> '{name}' = ?1 AND json_extract(d, '$.{name}') = 1\"));
}
",
    );
}

#[test]
fn accepts_tests_and_crates_without_a_driver() {
    let source = "
fn f(conn: &Connection, name: &str) { conn.execute(&format!(\"SELECT '{name}'\"), []); }
";
    assert_eq!(lines("driver", CRATES, source), vec![2]);
    assert_eq!(lines("no-driver", "", source), Vec::<usize>::new());
    silent("test", &format!("#[cfg(test)]\nmod tests {{{source}}}\n"));
}

#[test]
fn accepts_values_not_known_to_be_text() {
    silent(
        "typeless",
        "
struct Row { status: Status }
impl Row {
    fn f(&self, conn: &Connection, raw: &str, status: Status, count: i64, web: web::Path<i64>) {
        let id: UserId = raw.into();
        conn.execute(&format!(\"SELECT '{}'\", status.to_string().to_lowercase()), []);
        conn.execute(&format!(\"SELECT '{}'\", format!(\"{:?}\", self.status).to_lowercase()), []);
        conn.execute(&format!(\"SELECT '{}', '{id}', '{web}'\", count.to_string().trim()), []);
        conn.execute(&format!(\"SELECT '{}'\", self.0), []);
    }
}
",
    );
}

#[test]
fn accepts_values_checked_before() {
    silent(
        "checked",
        "
impl Row {
    fn field(&self, conn: &Connection, kind: &str) {
        validate_name(&self.name)?;
        conn.execute(&format!(\"SELECT '{}'\", self.name), []);
    }
    fn quote(&self, conn: &Connection) {
        if self.name.contains('\\'') { return Err(bad()); }
        conn.execute(&format!(\"SELECT '{}'\", self.name), []);
    }
}
fn derived(conn: &Connection, name: &str) {
    validate_name(name)?;
    let like = format!(\"%{name}%\");
    conn.execute(&format!(\"SELECT '{like}'\"), []);
}
fn matched(conn: &Connection, kind: &str) {
    match kind { \"a\" | \"b\" => {} _ => return Err(bad()) }
    conn.execute(&format!(\"SELECT '{kind}'\"), []);
}
fn inside(conn: &Connection, kind: &str) {
    match kind { \"a\" | \"b\" => conn.execute(&format!(\"SELECT '{kind}'\"), []), _ => other() }
}
fn compared(conn: &Connection, kind: &str) {
    if kind != \"a\" && kind != \"b\" { return Err(bad()); }
    conn.execute(&format!(\"SELECT '{kind}'\"), []);
}
fn told(conn: &Connection, kind: &str) {
    if !matches!(kind, \"a\" | \"b\") { return Err(bad()); }
    conn.execute(&format!(\"SELECT '{kind}'\"), []);
}
",
    );
}

#[test]
fn reports_values_whose_check_says_nothing_about_quotes() {
    let source = "
fn empty(conn: &Connection, name: &str) {
    if name.is_empty() { return; }
    conn.execute(&format!(\"SELECT '{name}'\"), []);
}
fn other(conn: &Connection, q: &Query, name: &str) {
    let found = name.contains(\"x\");
    validate(q.kind);
    conn.execute(&format!(\"SELECT '{name}'\"), []);
}
fn late(conn: &Connection, name: &str) {
    conn.execute(&format!(\"SELECT '{name}'\"), []);
    matches!(name, \"a\");
}
";
    assert_eq!(lines("unchecked", CRATES, source), vec![4, 9, 12]);
}

#[test]
fn accepts_values_made_safe_on_the_way() {
    silent(
        "safe",
        "
fn f(conn: &Connection, name: &str, escaped_name: &str) {
    let mut doubled = name.to_string();
    doubled = doubled.replace('\\'', \"''\");
    let mut kept = name.to_string();
    kept.retain(|letter| letter.is_ascii_alphanumeric());
    conn.execute(&format!(\"SELECT '{doubled}', '{kept}', '{escaped_name}'\"), []);
    let other = name.replace(QUOTE, \"''\");
    conn.execute(&format!(\"SELECT '{other}', '{}'\", name.replace(\"\\x27\", \"''\")), []);
    conn.execute(&format!(\"SELECT json_extract(d, '$.{name}.{name}')\"), []);
    let id = Uuid::new_v4().to_string();
    let row = Row { id };
    conn.execute(&format!(\"SELECT '{}'\", row.id), []);
}
struct Row { id: String }
",
    );
}

#[test]
fn reads_text_put_together_in_pieces() {
    let source = "
fn f(conn: &Connection, name: &str, order: &str) {
    let mut sql = String::new();
    sql.push_str(\"SELECT * FROM t WHERE a = '\");
    sql.push_str(name);
    sql.push('\\'');
    sql.push_str(\" ORDER BY \");
    sql.push_str(order);
    conn.execute(&sql, []);
    let clause = format!(\"a = '{name}'\");
    conn.execute(&format!(\"SELECT * FROM t WHERE {clause}\"), []);
    let mut grown = \"SELECT * FROM t\".to_string();
    grown = format!(\"{grown} WHERE a = '{name}'\");
    conn.execute(&grown, []);
    let mut written = String::from(\"SELECT * FROM t\");
    write!(written, \" WHERE a = '{name}'\").unwrap();
    conn.execute(&written, []);
    let mut lent = String::from(\"SELECT * FROM t\");
    write!(&mut lent, \" WHERE a = '{}'\", name).unwrap();
    conn.execute(&lent, []);
}
";
    assert_eq!(lines("pieces", CRATES, source), vec![5, 10, 13, 16, 19]);
}

#[test]
fn reads_the_callers_of_a_private_function() {
    let source = "
fn count(conn: &Connection, kind: &str) { conn.execute(&format!(\"SELECT '{kind}'\"), []); }
fn f(conn: &Connection, x: &str, y: &str) {
    count(conn, \"a\");
    items().count();
    s.put(conn, \"x\");
    for name in [x, \"b\"] { conn.execute(&format!(\"SELECT '{}'\", name.to_string()), []); }
    for name in vec![\"a\", KEY] { conn.execute(&format!(\"SELECT '{name}'\"), []); }
    for (name, _) in [(\"a\", \"b\"), (\"c\", \"d\")] { conn.execute(&format!(\"SELECT '{name}'\"), []); }
}
impl Put for S {
    fn put(&self, conn: &Connection, name: &str) { conn.execute(&format!(\"SELECT '{name}'\"), []); }
}
pub fn shown(conn: &Connection, name: &str) { conn.execute(&format!(\"SELECT '{name}'\"), []); }
fn g(conn: &Connection) { shown(conn, \"a\"); }
";
    assert_eq!(lines("callers", CRATES, source), vec![12, 14]);
}

#[test]
fn reports_values_of_calls_that_are_no_catalog_lookup() {
    let source = "
fn f(conn: &Connection, payload: &str, db_password: &str, name: &str) {
    conn.execute(&format!(\"SELECT pg_notify('ch', '{payload}')\"), []);
    conn.execute(&format!(\"ALTER ROLE app PASSWORD '{db_password}'\"), []);
    conn.execute(&format!(\"SELECT 1 FROM pg_roles WHERE rolname = '{name}'\"), []);
}
";
    assert_eq!(lines("calls", CRATES, source), vec![3, 4]);
}

#[test]
fn says_which_value_and_what_to_do() {
    let source = "fn f(conn: &Connection, name: &str) { conn.execute(&format!(\"SELECT '{name}'\"), []); }\n";
    let sources = [("src/lib.rs", "mod a;\n"), ("src/a.rs", source)];
    let said = messages(&FormattedQuery, "sql-said", "deadpool-postgres = \"0.14\"\n", &sources);
    assert_eq!(said.len(), 1);
    assert!(said[0].starts_with("`name` is put between the quotes") && said[0].contains("Bind it as a parameter"));
}
