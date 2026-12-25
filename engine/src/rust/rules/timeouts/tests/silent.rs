use super::{ALL, found, quiet};

#[test]
fn a_limit_around_the_future() {
    quiet(
        "around",
        "async fn f() { tokio::time::timeout(LIMIT, reqwest::get(U)).await }\n",
    );
    quiet(
        "block",
        "async fn f() { timeout(LIMIT, async { reqwest::get(U).await?.text().await }).await }\n",
    );
    quiet(
        "kept",
        "async fn f() { let answer = reqwest::get(U); timeout(LIMIT, answer).await }\n",
    );
    let work =
        "async fn f() { let work = async { reqwest::get(U).await?.text().await }; timeout(LIMIT, work).await }\n";
    quiet("work", work);
    let all = "async fn f(us: &[String]) { let all = us.iter().map(|u| reqwest::get(u)); timeout(LIMIT, join_all(all)).await }\n";
    quiet("all", all);
    quiet("method", "async fn f() { reqwest::get(U).timeout(LIMIT).await }\n");
    quiet("own", "async fn f() { with_deadline(LIMIT, reqwest::get(U)).await }\n");
    let blocking = "async fn f() { timeout(LIMIT, spawn_blocking(|| ureq::get(U).call())).await }\n";
    quiet("blocking", blocking);
    let client = "async fn f() { let c = reqwest::Client::new(); let r = c.get(U); timeout(LIMIT, r.send()).await }\n";
    quiet("client", client);
}

#[test]
fn a_race_with_a_sleep() {
    let select =
        "async fn f() { tokio::select! { a = reqwest::get(U) => a, _ = tokio::time::sleep(LIMIT) => stop() } }\n";
    quiet("select", select);
    let pinned = "
async fn f() {
    let answer = reqwest::get(U);
    tokio::pin!(answer);
    tokio::select! { a = &mut answer => a, _ = sleep(LIMIT) => stop() }
}
";
    quiet("pinned", pinned);
}

#[test]
fn a_function_that_runs_under_a_limit() {
    let source = "
async fn read(u: &str) -> R { reqwest::get(u).await }
async fn step(u: &str) -> R { read(u).await }
async fn all() { timeout(LIMIT, step(U)).await }
";
    quiet("caller", source);
    let caller = "use demo::read;\nasync fn all() { tokio::time::timeout(LIMIT, crate::a::read(U)).await }\n";
    let sources = [
        ("src/lib.rs", "mod a;\nmod b;\n"),
        (
            "src/a.rs",
            "pub async fn read(u: &str) -> R { reqwest::get(u).await }\n",
        ),
        ("src/b.rs", caller),
    ];
    assert_eq!(found("caller-file", ALL, &sources), Vec::<usize>::new());
    let between = [
        ("src/lib.rs", "mod a;\nmod b;\nmod c;\n"),
        (
            "src/a.rs",
            "pub async fn read(u: &str) -> R { reqwest::get(u).await }\n",
        ),
        ("src/b.rs", "pub async fn step() -> R { crate::a::read(U).await }\n"),
        (
            "src/c.rs",
            "async fn all() { timeout(LIMIT, crate::b::step()).await }\n",
        ),
    ];
    assert_eq!(found("caller-between", ALL, &between), Vec::<usize>::new());
}

#[test]
fn a_limit_on_a_ureq_request() {
    quiet("ureq2", "fn f() { ureq::get(U).timeout(LIMIT).call(); }\n");
    quiet(
        "ureq3",
        "fn f() { ureq::get(U).config().timeout_global(Some(LIMIT)).build().call(); }\n",
    );
    quiet(
        "ureq-kept",
        "fn f() { let r = ureq::get(U); let r = r.timeout(LIMIT); r.call(); }\n",
    );
    quiet(
        "ureq-given",
        "fn f(u: &str) -> ureq::Request { ureq::get(u).set(\"a\", \"b\") }\n",
    );
}

#[test]
fn an_endpoint_with_a_limit() {
    let source = "
use tonic::transport::Endpoint;
fn whole(a: String) { Endpoint::from_shared(a)?.timeout(LIMIT).connect_lazy() }
fn connecting(a: String) { Endpoint::from_shared(a)?.connect_timeout(LIMIT).connect_lazy() }
fn alive(a: String) { Endpoint::from_shared(a)?.http2_keep_alive_interval(EACH).connect_lazy() }
fn given(a: String) -> Endpoint { Endpoint::from_shared(a) }
fn socket(a: String) { Endpoint::from_shared(a)?.connect_with_connector(local) }
";
    quiet("endpoint", source);
    let request = "
fn channel(a: String) { tonic::transport::Endpoint::from_shared(a)?.connect_lazy() }
async fn ask(c: Client) { let mut r = Request::new(1); r.set_timeout(LIMIT); c.ask(r).await }
";
    quiet("endpoint-request", request);
}

#[test]
fn a_client_with_a_limit() {
    let fallback = "fn f() -> C { reqwest::Client::builder().timeout(LIMIT).build().unwrap_or_else(|_| reqwest::Client::new()) }\n";
    quiet("fallback", fallback);
    let matched = "fn f() -> C { match reqwest::Client::builder().timeout(LIMIT).build() { Ok(c) => c, Err(_) => reqwest::Client::new() } }\n";
    quiet("matched", matched);
    let kept = "fn f() -> C { let mut b = reqwest::Client::builder(); if let Some(t) = limit { b = b.timeout(t); } b.build() }\n";
    quiet("builder", kept);
    let finished = "fn f() -> C { let b = reqwest::Client::builder(); let b = finish(b); b.build() }\n";
    quiet("finished", finished);
    let request = "fn f() { let c = reqwest::Client::new(); let mut r = Request::new(GET, U); *r.timeout_mut() = Some(LIMIT); c.execute(r); }\n";
    quiet("execute", request);
}

#[test]
fn a_client_that_leaves_beside_a_limit_that_may_be_its_own() {
    let source = "
struct Api { client: reqwest::Client }
impl Api {
    fn new() -> Api { Api { client: reqwest::Client::new() } }
    async fn read(&self) { self.client.get(U).timeout(LIMIT).send().await }
}
";
    quiet("field", source);
}

#[test]
fn a_request_from_a_browser() {
    let source = "#[cfg(target_arch = \"wasm32\")]\nasync fn f() { reqwest::get(U).await }\n";
    quiet("browser", source);
}

#[test]
fn a_client_that_stops_by_itself() {
    quiet("blocking-get", "fn f() { reqwest::blocking::get(U); }\n");
}

#[test]
fn a_client_that_is_only_tried() {
    let source = "
fn quick() { reqwest::Client::builder().timeout(LIMIT).build(); }
fn valid(c: Certificate) -> bool { reqwest::Client::builder().add_root_certificate(c).build().is_ok() }
fn checked(p: Proxy) -> Result<(), E> { reqwest::Client::builder().proxy(p).build().map(|_| ()) }
";
    quiet("tried", source);
}

#[test]
fn many_other_calls_beside_a_limit_are_read_quickly() {
    let body: String = (0..4000)
        .map(|at| format!("let v{at} = part{at}(v0, {at}); "))
        .collect();
    let source = format!(
        "fn f() {{ let v0 = 1; {body} c.get(U).timeout(LIMIT).send(); }}\nfn g() {{ reqwest::Client::new(); }}\n"
    );
    let started = std::time::Instant::now();
    quiet("many-calls", &source);
    assert!(started.elapsed().as_secs() < 5);
}

#[test]
fn many_variables_in_a_row_are_followed_quickly() {
    let steps: String = (0..400)
        .map(|at| format!("let r{} = r{at}.header(1, 2); ", at + 1))
        .collect();
    let source = format!("fn f() {{ let r0 = ureq::get(U); {steps} r400.timeout(LIMIT).call(); }}\n");
    let started = std::time::Instant::now();
    quiet("long", &source);
    assert!(started.elapsed().as_secs() < 5);
}

#[test]
fn an_old_reqwest_that_gives_up_by_itself() {
    let source = "fn f() { reqwest::get(U); reqwest::Client::new(); }\n";
    assert_eq!(
        found("reqwest-09", "reqwest = \"0.9\"\n", &[("src/lib.rs", source)]),
        Vec::<usize>::new()
    );
    assert_eq!(
        found("reqwest-08", "reqwest = \"0.8\"\n", &[("src/lib.rs", source)]),
        Vec::<usize>::new()
    );
    assert_eq!(
        found("reqwest-07", "reqwest = \"0.7\"\n", &[("src/lib.rs", source)]),
        vec![1, 1]
    );
    assert_eq!(
        found("reqwest-010", "reqwest = \"0.10\"\n", &[("src/lib.rs", source)]),
        vec![1, 1]
    );
}

#[test]
fn a_channel_behind_a_timeout_layer() {
    let wrapped = "async fn f(a: String) { let c = tonic::transport::Endpoint::from_shared(a)?.connect().await?; Timeout::new(c, LIMIT) }\n";
    quiet("tower", wrapped);
    let dialed = "async fn f(a: String) { let e = tonic::transport::Endpoint::from_shared(a)?; let dial = Dial::new(e.uri()); dial.connect().await }\n";
    quiet("dialed", dialed);
}

#[test]
fn futures_that_are_collected_and_then_limited() {
    let source = "
async fn read(u: String) { reqwest::get(u).await; }
async fn all(us: &[String]) {
    let reads = us.iter().map(|u| read(u.clone())).collect::<JoinSet<_>>();
    timeout(LIMIT, reads.join_all()).await;
}
async fn load(u: String) { reqwest::get(u).await; }
async fn some(us: &[String]) {
    let mut set = JoinSet::new();
    for u in us { set.spawn(load(u.clone())); }
    timeout(LIMIT, set.join_all()).await;
}
";
    quiet("collected", source);
}

#[test]
fn a_statement_that_only_tests_run() {
    quiet(
        "statement",
        "fn f() {\n    #[cfg(test)]\n    let a = ureq::get(U).call();\n}\n",
    );
}

#[test]
fn a_file_for_the_browser() {
    let sent = "pub async fn read() { reqwest::get(U).await; }\n";
    assert!(found("browser", ALL, &[("src/lib.rs", "mod wasm;\n"), ("src/wasm.rs", sent)]).is_empty());
    assert!(
        found(
            "browser-folder",
            ALL,
            &[("src/lib.rs", "mod wasm;\n"), ("src/wasm/mod.rs", sent)]
        )
        .is_empty()
    );
}
