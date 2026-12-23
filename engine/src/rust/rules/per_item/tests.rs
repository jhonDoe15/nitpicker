use crate::engine::FileRule;
use crate::engine::finding::Finding;
use crate::engine::source::SourceFile;
use crate::rust::rules::per_item::io::IoInLoop;
use crate::rust::rules::per_item::regex::RegexPerCall;
use std::path::PathBuf;

pub fn run(rule: &dyn FileRule, name: &str, manifest: &str, sources: &[(&str, &str)]) -> Vec<(String, usize)> {
    let root: PathBuf = std::env::temp_dir().join(format!("nitpicker-per-item-{}-{name}", std::process::id()));
    std::fs::create_dir_all(root.join("src")).expect("folder");
    let package = format!("[package]\nname = \"demo\"\nedition = \"2021\"\n[dependencies]\n{manifest}");
    std::fs::write(root.join("Cargo.toml"), package).expect("manifest");
    for (path, text) in sources {
        std::fs::write(root.join(path), text).expect("source");
    }
    let mut found: Vec<Finding> = Vec::new();
    for (path, text) in sources {
        let path = root.join(path);
        let tree = crate::engine::runner::parse_text(text, &crate::rust::Rust).expect("tree");
        let shown = path.to_string_lossy().into_owned();
        let (names, lone_returns) = Default::default();
        let file = SourceFile { path: shown, text: text.to_string(), tree, names, lone_returns };
        rule.check(&file, &mut found);
    }
    let project: Box<crate::engine::Project> = Box::new(());
    rule.finish(project.as_ref(), &mut found);
    std::fs::remove_dir_all(&root).ok();
    found.sort();
    let file = |path: &str| path.rsplit(['/', '\\']).next().unwrap_or_default().to_string();
    found.iter().map(|one| (file(&one.file), one.line)).collect()
}

fn io(name: &str, library: &str) -> Vec<usize> {
    let rule = IoInLoop::default();
    let dependencies = "sqlx = \"0.8\"\nreqwest = \"0.12\"\ndiesel = \"2\"\ntokio-postgres = \"0.7\"\n";
    let lib = "mod a;\n";
    let found = run(&rule, name, dependencies, &[("src/lib.rs", lib), ("src/a.rs", library)]);
    found.into_iter().map(|(_, line)| line).collect()
}

#[test]
fn reports_a_query_and_a_request_per_item() {
    let text = "
async fn save(pool: &P, ids: &[i64]) {
    for id in ids {
        sqlx::query(\"delete\").bind(id).execute(pool).await;
        sqlx::query!(\"delete\", id).execute(pool).await;
    }
    let found = ids.iter().map(|id| sqlx::query_scalar(\"x\").bind(id).fetch_one(pool));
}
async fn read(deps: &[D], conn: &mut Conn, client: &tokio_postgres::Client, http: &reqwest::Client) {
    for dep in deps {
        crates::table.filter(name.eq(dep)).first(conn);
        client.query_one(\"x\", &[dep]).await;
        http.get(dep).send().await;
    }
}
";
    assert_eq!(io("direct", text), vec![4, 5, 7, 11, 12, 13]);
}

#[test]
fn follows_project_functions() {
    let text = "
struct Repo;
impl Repo {
    async fn one(&self, id: i64) { sqlx::query(\"x\").bind(id).execute(&self.pool).await; }
    async fn outer(id: i64) { load(id).await; }
    async fn all(&self, ids: &[i64]) {
        for id in ids {
            self.one(id).await;
            Self::outer(id).await;
            crate::a::load(id).await;
            pure(id);
        }
    }
}
async fn load(id: i64) { sqlx::query(\"x\").bind(id).execute(pool()).await; }
fn pure(id: i64) {}
";
    assert_eq!(io("helpers", text), vec![8, 9, 10]);
}

#[test]
fn stays_silent_where_the_loop_is_not_one_query_per_item() {
    let text = "
async fn quiet(pool: &P, ids: &[i64], http: &reqwest::Client, urls: &[String], mirrors: &[String]) {
    for chunk in ids.chunks(100) { sqlx::query(\"x\").bind(chunk).execute(pool).await; }
    for attempt in 0..3 { sqlx::query(\"x\").execute(pool).await; }
    for table in [\"a\", \"b\"] { sqlx::query(table).execute(pool).await; }
    for table in TABLES { sqlx::query(table).execute(pool).await; }
    loop { sqlx::query(\"page\").fetch_all(pool).await; }
    while more { sqlx::query(\"page\").fetch_all(pool).await; }
    let one = ids.first().map(|id| sqlx::query(\"x\").bind(id).execute(pool));
    for id in ids { sqlx::query(\"x\").execute(pool).await; tokio::time::sleep(PAUSE).await; }
    for mirror in mirrors { if let Ok(found) = http.get(mirror).send().await { return found; } }
    let all = futures::future::join_all(urls.iter().map(|url| http.get(url).send())).await;
    let some = stream::iter(urls.iter()).map(|url| http.get(url).send()).buffer_unordered(4);
    for id in ids { sender.send(id); cache.load(Ordering::Relaxed); values.first(); }
    for id in ids { cached(pool, id).await; }
    for id in ids { let tx = pool.begin().await; sqlx::query(\"x\").execute(tx).await; }
    for id in ids { tokio::spawn(async move { sqlx::query(\"x\").execute(pool).await; }); }
}
async fn cached(pool: &P, id: i64) {
    if let Some(found) = CACHE.get(id) { return found; }
    sqlx::query(\"x\").bind(id).execute(pool).await;
}
#[cfg(test)]
mod tests {
    fn seed(ids: &[i64]) { for id in ids { sqlx::query(\"x\").execute(pool); } }
}
";
    assert_eq!(io("quiet", text), Vec::<usize>::new());
}

#[test]
fn reports_a_pattern_compiled_by_a_function_called_in_a_loop() {
    let helper = "
use regex::Regex;
pub fn words(line: &str) -> usize { Regex::new(r\"\\w+\").unwrap().find_iter(line).count() }
pub fn inner(line: &str) -> bool { Regex::new(\"a\").unwrap().is_match(line) }
pub fn outer(line: &str) -> bool { inner(line) }
pub fn once(line: &str) -> bool { Regex::new(\"a\").unwrap().is_match(line) }
pub fn kept() -> Regex { Regex::new(\"a\").unwrap() }
pub fn lazy(line: &str) -> bool { static R: LazyLock<Regex> = LazyLock::new(|| Regex::new(\"a\").unwrap()); true }
pub fn built(line: &str, part: &str) -> bool { Regex::new(part).unwrap().is_match(line) }
";
    let caller = "
use crate::b::{words, outer, kept, lazy, built, once};
fn count(lines: &[String]) {
    for line in lines { words(line); outer(line); kept(); lazy(line); built(line, \"a\"); }
    once(\"x\");
}
";
    let rule = RegexPerCall::default();
    let sources = [("src/lib.rs", "mod a;\nmod b;\n"), ("src/a.rs", caller), ("src/b.rs", helper)];
    let found = run(&rule, "regex", "regex = \"1\"\n", &sources);
    assert_eq!(found, vec![("b.rs".to_string(), 3), ("b.rs".to_string(), 4)]);
}
