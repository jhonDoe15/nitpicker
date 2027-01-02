use super::names::{Names, only_queries};
use crate::rust::context::Listed;
use crate::rust::rules::per_item::queries::library;
use crate::rust::rules::support::View;

fn read_as_queries(name: &str, body: &str) -> usize {
    let root = std::env::temp_dir().join(format!("nitpicker-only-queries-{}-{name}", std::process::id()));
    std::fs::create_dir_all(root.join("src")).expect("folder");
    let manifest = "[package]\nname = \"demo\"\nedition = \"2021\"\n[dependencies]\nsqlx = \"0.8\"\n";
    std::fs::write(root.join("Cargo.toml"), manifest).expect("manifest");
    let text = format!("async fn load(pool: &PgPool, id: i64) -> Result<()> {{ {body} Ok(()) }}\n");
    let path = root.join("src/lib.rs");
    std::fs::write(&path, text).expect("source");
    let listed = Listed::new(path, "src/lib.rs".to_string());
    let view = View::of(listed.file().expect("tree"));
    let mut names = Names::default();

    let queries = view
        .all()
        .filter(|node| view.kind(*node) == "call_expression" && library(&view, *node).is_some());
    let found = queries.filter_map(|call| only_queries(&view, call, &mut names)).count();

    std::fs::remove_dir_all(&root).ok();
    found
}

const QUERY: &str = "sqlx::query(\"DELETE FROM lines WHERE id = $1\").bind(id).execute(pool)";

#[test]
fn a_function_is_read_once_however_many_queries_it_has() {
    assert_eq!(read_as_queries("alone", &format!("{QUERY}.await?; {QUERY}.await?;")), 1);
}

#[test]
fn a_function_with_work_beside_every_query_is_left() {
    let awaited = format!("{QUERY}.await?; {QUERY}.await?; notify().await;");
    let shared = QUERY.replace("(pool)", "(&POOL)");
    let blocking = format!("{shared}.await?; {shared}.await?; crate::notify(&POOL);");
    assert_eq!(read_as_queries("awaited", &awaited), 0);
    assert_eq!(read_as_queries("blocking", &blocking), 0);
}

#[test]
fn work_beside_one_query_does_not_hide_a_later_query_that_is_part_of_it() {
    let body = format!("{QUERY}.await?; timed({QUERY}).await;");
    assert_eq!(read_as_queries("part", &body), 1);
}
