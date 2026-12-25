use super::{ALL, expect, found, quiet};
use crate::rust::rules::timeouts::site::may_run_a_request;

#[test]
fn a_function_given_by_name() {
    let source = "
async fn load(u: &String) { reqwest::get(u).await; }
async fn all(us: &[String]) { timeout(LIMIT, join_all(us.iter().map(load))).await }
";
    quiet("named", source);
    let route = format!("{source}fn app() {{ Router::new().route(PATH, get(load)) }}\n");
    expect("named-route", &route, &[2]);
}

#[test]
fn a_function_that_some_callers_do_not_limit() {
    let some = "
struct Reporter;
impl Reporter { async fn report(&self, u: &str) { reqwest::get(u).await; } }
async fn quick(r: &Reporter) { timeout(LIMIT, r.report(U)).await }
async fn slow(r: &Reporter) { r.report(U).await }
";
    expect("some", some, &[3]);
    let through = "
async fn load() { reqwest::get(U).await; }
async fn step() { load().await }
async fn quick() { timeout(LIMIT, load()).await; timeout(LIMIT, step()).await; }
async fn slow() { step().await }
";
    expect("some-through", through, &[2]);
    let tested = "
async fn load() { reqwest::get(U).await; }
async fn quick() { timeout(LIMIT, load()).await }
#[cfg(test)]
mod tests { async fn f() { load().await } }
";
    quiet("some-tested", tested);
}

#[test]
fn methods_with_one_name_that_are_all_limited() {
    let source = "
impl A { async fn probe(&self) { reqwest::get(U).await; } }
impl B { async fn probe(&self) { reqwest::get(V).await; } }
async fn all(a: &A, b: &B) { timeout(LIMIT, a.probe()).await; timeout(LIMIT, b.probe()).await; }
";
    quiet("probes", source);
    let sources = [
        ("src/lib.rs", "mod a;\nmod b;\nmod c;\n"),
        ("src/a.rs", "pub async fn read() { reqwest::get(U).await; }\n"),
        ("src/b.rs", "\npub async fn read() { reqwest::get(U).await; }\n"),
        (
            "src/c.rs",
            "async fn all() { timeout(LIMIT, crate::a::read()).await; crate::b::read().await }\n",
        ),
    ];
    assert_eq!(found("modules", ALL, &sources), vec![2]);
}

#[test]
fn a_limited_call_of_something_else() {
    let sent = "
async fn send(at: u8) { reqwest::get(U).await; }
async fn f(tx: Sender<u8>) { timeout(LIMIT, tx.send(1)).await }
";
    expect("else-send", sent, &[2]);
    let made = "
struct Api { client: reqwest::Client }
impl Api { fn new() -> Api { let client = reqwest::Client::new(); client.get(U).send(); Api { client } } }
async fn f() { timeout(LIMIT, async { TcpListener::new() }).await }
";
    expect("else-new", made, &[3]);
}

#[test]
fn a_client_that_outlives_the_limited_call() {
    let kept = "
struct Api { client: reqwest::Client }
pub fn open() -> (Api, u8) { let client = reqwest::Client::new(); (Api { client }, 1) }
pub fn store(api: &mut Api) { api.client = reqwest::Client::builder().build().unwrap(); }
pub fn early() -> Client { if A { return Client(reqwest::Client::new()); } other() }
";
    let limited = "
use crate::a::{early, open, store};
async fn all(api: &mut Api) { timeout(LIMIT, async { open(); store(api); early(); }).await }
";
    let sources = [
        ("src/lib.rs", "mod a;\nmod b;\n"),
        ("src/a.rs", kept),
        ("src/b.rs", limited),
    ];
    assert_eq!(found("outlives", ALL, &sources), vec![3, 4, 5]);
    let inside = "
async fn step() { let client = reqwest::Client::new(); run(&client).await }
async fn all() { timeout(LIMIT, step()).await }
";
    quiet("inside", inside);
}

#[test]
fn functions_that_call_each_other() {
    let ring = "
async fn a() { reqwest::get(U).await; b().await }
async fn b() { a().await }
";
    expect("ring", ring, &[2]);
    quiet(
        "ring-limited",
        &format!("{ring}async fn all() {{ timeout(LIMIT, a()).await }}\n"),
    );
}

#[test]
fn calls_are_read_where_a_request_can_run() {
    let near = |name: &str, dependencies: &str| {
        let folder = std::env::temp_dir().join(format!("nitpicker-near-{name}-{}", std::process::id()));
        std::fs::create_dir_all(folder.join("src")).expect("folder");
        let manifest = format!("[package]\nname = \"{name}\"\n[dependencies]\n{dependencies}");
        std::fs::write(folder.join("Cargo.toml"), manifest).expect("manifest");
        let answer = may_run_a_request(&folder.join("src/lib.rs").to_string_lossy());
        std::fs::remove_dir_all(&folder).expect("removed");
        answer
    };
    assert!(near("own", "http = { package = \"reqwest\", version = \"0.12\" }\n"));
    assert!(near("path", "client = { path = \"../client\" }\n"));
    assert!(!near("none", "serde = \"1\"\n"));
}
