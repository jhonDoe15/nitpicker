mod methods;
mod quiet;
mod reported;
mod review;
mod whole_list;

use crate::rust::rules::per_item::io::IoInLoop;
use crate::rust::rules::per_item::tests::run;

const LIBRARIES: &str = "sqlx = \"0.8\"\ndiesel = \"2\"\ntokio-postgres = \"0.7\"\n";

fn io_with(name: &str, dependencies: &str, library: &str) -> Vec<usize> {
    let sources = [("src/lib.rs", "mod a;\n"), ("src/a.rs", library)];
    run(&IoInLoop::default(), name, dependencies, &sources)
        .into_iter()
        .map(|(_, line)| line)
        .collect()
}

fn io(name: &str, library: &str) -> Vec<usize> {
    io_with(name, LIBRARIES, library)
}

#[test]
fn a_trait_with_a_second_implementation_in_a_sqlite_file_is_left() {
    let names = "
use crate::Names;
pub struct Pg { pool: PgPool }
#[async_trait]
impl Names for Pg {
    async fn label(&self, id: i64) -> Result<String> {
        sqlx::query_scalar(\"SELECT name FROM customers WHERE id = $1\").bind(id).fetch_one(&self.pool).await
    }
}
pub async fn all(names: &dyn Names, ids: &[i64]) -> Result<()> { for id in ids { names.label(*id).await?; } Ok(()) }
";
    let lite = "
use crate::Names;
pub struct Lite { pool: SqlitePool }
#[async_trait]
impl Names for Lite { async fn label(&self, id: i64) -> Result<String> { Ok(String::new()) } }
";
    let lib = "mod a;\nmod b;\n#[async_trait]\npub trait Names { async fn label(&self, id: i64) -> Result<String>; }\n";
    let found = |name: &str, other: &str| {
        let sources = [("src/lib.rs", lib), ("src/a.rs", names), ("src/b.rs", other)];
        run(&IoInLoop::default(), name, LIBRARIES, &sources).len()
    };
    assert_eq!(found("trait-only", ""), 1);
    assert_eq!(found("trait-lite", lite), 0);
}

#[test]
fn thousands_of_queries_in_one_function_are_read_in_proportion_to_their_number() {
    let pass = "for id in ids { sqlx::query(\"DELETE FROM orders WHERE id = $1\").bind(id).execute(pool).await?; }\n";
    let library = |end: &str| {
        format!(
            "pub async fn f(pool: &PgPool, ids: &[i64]) -> Result<()> {{\n{}{end}Ok(())\n}}\n",
            pass.repeat(1_500)
        )
    };
    let started = std::time::Instant::now();

    let found =
        [("long-alone", ""), ("long-beside", "notify().await;\n")].map(|(name, end)| io(name, &library(end)).len());

    assert_eq!(found, [1_500, 1_500]);
    let taken = started.elapsed();
    assert!(taken < std::time::Duration::from_secs(20), "took {taken:?}");
}
