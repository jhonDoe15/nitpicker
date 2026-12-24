use crate::rust::rules::per_item::io::IoInLoop;
use crate::rust::rules::per_item::regex::RegexPerCall;
use crate::rust::rules::per_item::tests::run;

fn io(name: &str, library: &str) -> Vec<usize> {
    let dependencies = "sqlx = \"0.8\"\nreqwest = \"0.12\"\ndiesel = \"2\"\n";
    let sources = [("src/lib.rs", "mod a;\n"), ("src/a.rs", library)];
    let found = run(&IoInLoop::default(), name, dependencies, &sources);
    found.into_iter().map(|(_, line)| line).collect()
}

fn regex(name: &str, library: &str) -> Vec<usize> {
    let sources = [("src/lib.rs", "mod a;\n"), ("src/a.rs", library)];
    let found = run(&RegexPerCall::default(), name, "regex = \"1\"\n", &sources);
    found.into_iter().map(|(_, line)| line).collect()
}

#[test]
fn stays_silent_when_the_call_runs_at_most_once_or_is_not_repeated() {
    let text = "
async fn quiet(pool: &P, ids: &[i64], http: &reqwest::Client, urls: &[String], pools: &[P], retries: u8) {
    ids.iter().next().map(|id| sqlx::query(\"x\").bind(id).execute(pool));
    ids.iter().max().and_then(|id| Some(sqlx::query(\"x\").bind(id).execute(pool)));
    for url in urls { let Ok(found) = http.get(url).send().await else { continue }; return found; }
    for url in urls { let res = http.get(url).send().await; if res.is_ok() { return res; } }
    for id in ids { if *id > 0 { sqlx::query(\"x\").execute(pool).await; break; } }
    for id in ids { if done(id) { continue; } sqlx::query(\"x\").execute(pool).await; return; }
    for n in 0..retries { if sqlx::query(\"x\").execute(pool).await.is_ok() { break; } }
    for pool in pools { sqlx::query(\"vacuum\").execute(pool).await; }
    for group in id_chunks { sqlx::query(\"x\").bind(group).execute(pool).await; }
    let tables = [\"a\", \"b\"];
    for table in tables { sqlx::query(table).execute(pool).await; }
    for id in ids { notify(*id); detach(*id); cached_user(*id).await; setting(*id).await; }
    let all: Vec<_> = urls.iter().map(|url| http.get(url).send()).collect();
    futures::future::join_all(all).await;
}
fn notify(id: i64) { tokio::spawn(async move { audit(id).await; }); }
fn detach(id: i64) { tokio::task::spawn(audit(id)); }
async fn audit(id: i64) { sqlx::query(\"x\").execute(pool()).await; }
async fn cached_user(id: i64) { if let Some(found) = CACHE.get(id) { return found; } audit(id).await; }
async fn setting(id: i64) { CELL.get_or_init(|| audit(id)).await; }
fn done(id: &i64) -> bool { true }
";
    assert_eq!(io("once", text), Vec::<usize>::new());
}

#[test]
fn stays_silent_when_two_functions_share_a_name() {
    let text = "
struct Repo<T>(T);
impl Repo<Pg> { fn get(&self) { sqlx::query(\"x\").execute(pool()); } }
impl Repo<Mem> {
    fn get(&self) {}
    fn all(&self, ids: &[i64]) { for id in ids { self.get(); } }
}
";
    assert_eq!(io("twice", text), Vec::<usize>::new());
}

#[test]
fn reports_through_globs_locals_pointers_and_blocking_requests() {
    let text = "
use diesel::prelude::*;
struct Api { http: std::sync::Arc<reqwest::Client> }
impl Api {
    async fn all(&self, pool: &P, ids: &[i64]) {
        for id in ids {
            sqlx::query(\"x\").bind(id).execute(pool).await;
            let query = sqlx::query(\"x\").bind(id);
            query.execute(pool).await;
            self.http.get(\"x\").send().await;
            reqwest::blocking::get(\"x\");
        }
    }
}
";
    assert_eq!(io("plain", text), vec![7, 9, 10, 11]);
}

#[test]
fn a_channel_named_tx_is_not_a_connection() {
    let text = "
fn all(jobs: &[Job], tx: &std::sync::mpsc::Sender<u8>) { for job in jobs { job.execute(tx); } }
";
    assert_eq!(io("channel", text), Vec::<usize>::new());
}

#[test]
fn finds_patterns_behind_every_kind_of_loop() {
    let text = "
use regex::Regex;
fn tag(l: &str) -> bool { Regex::new(\"a\").unwrap().is_match(l) }
fn word(l: &str) -> bool { Regex::new(\"b\").unwrap().is_match(l) }
fn part(l: &str) -> bool { Regex::new(\"c\").unwrap().is_match(l) }
fn all(lines: &mut Lines, text: &str) {
    while let Some(l) = lines.next() { tag(l); }
    text.lines().filter(word).count();
    for c in text.lines().chunks(10) { part(c); }
    text.lines().filter(|l| Regex::new(\"d\").unwrap().is_match(l)).count();
}
";
    assert_eq!(regex("loops", text), vec![3, 4, 10]);
}

#[test]
fn leaves_patterns_that_are_compiled_once() {
    let text = "
use regex::Regex;
static C: OnceLock<Regex> = OnceLock::new();
fn tried(l: &str) -> bool { C.get_or_try_init(|| Regex::new(\"a\")); true }
#[cached::proc_macro::once]
fn memo() -> bool { Regex::new(\"a\").is_ok() }
fn table() -> usize { Regex::new(\"a\").unwrap().captures_len() }
fn size() -> usize { static T: LazyLock<usize> = LazyLock::new(|| table()); *T }
fn all(lines: &[String], cache: &mut Map) {
    for l in lines { tried(l); memo(); size(); cache.entry(l).or_insert_with(|| Regex::new(\"a\")); }
    lines.iter().next().map(|x| part(x));
}
fn part(l: &str) -> bool { Regex::new(\"c\").unwrap().is_match(l) }
";
    assert_eq!(regex("kept", text), Vec::<usize>::new());
}

#[test]
fn a_tests_folder_above_the_crate_does_not_hide_it() {
    let sources = [("src/lib.rs", "mod a;\n"), ("src/a.rs", "
fn all(p: &P, ids: &[i64]) { for id in ids { sqlx::query(\"x\").execute(p); } }
")];
    let found = run(&IoInLoop::default(), "examples/demo", "sqlx = \"0.8\"\n", &sources);
    assert_eq!(found.len(), 1);
}

#[test]
fn leaves_a_write_that_records_what_was_sent_and_a_transaction_of_its_own() {
    let text = "
async fn all(pool: &P, mailer: &Mailer, users: &[User], files: &[F]) {
    for user in users {
        mailer.send(user.mail()).await;
        sqlx::query(\"update users set told = true\").bind(user.id).execute(pool).await;
    }
    for user in users {
        mailer.send(user.mail()).await;
        mark_told(user.id).await;
    }
    for file in files { import(file).await; }
}
async fn mark_told(id: i64) { sqlx::query(\"update x\").execute(pool()).await; }
async fn import(file: &F) { let mut tx = pool().begin().await; sqlx::query(\"insert\").execute(&mut *tx).await; tx.commit().await; }
";
    assert_eq!(io("recorded", text), Vec::<usize>::new());
}

#[test]
fn reports_what_no_send_or_transaction_explains() {
    let text = "
async fn all(pool: &P, mailer: &Mailer, out: &Sender<u8>, notify: &Notify, users: &[User], admin: bool) {
    for user in users {
        sqlx::query(\"update users set tried = true\").execute(pool).await;
        mailer.send(user.mail()).await;
    }
    for user in users {
        mailer.send(user.mail()).await;
        sqlx::query(\"select * from users\").fetch_one(pool).await;
        read_user(user.id).await;
    }
    for user in users {
        out.send(1).await;
        notify.notify_one();
        sqlx::query(\"update x\").execute(pool).await;
    }
    for user in users {
        if admin { mailer.send(user.mail()).await; } else { sqlx::query(\"update x\").execute(pool).await; }
    }
    for user in users { traced(user.id).await; }
}
async fn read_user(id: i64) { sqlx::query(\"select 1\").execute(pool()).await; }
async fn traced(id: i64) { tracer.begin(\"load\"); sqlx::query(\"select 2\").execute(pool()).await; }
";
    assert_eq!(io("unrecorded", text), vec![4, 9, 10, 15, 18, 20]);
}
