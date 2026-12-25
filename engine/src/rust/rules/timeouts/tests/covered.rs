use super::{ALL, expect, found, quiet};

#[test]
fn a_timer_made_before_the_select() {
    let pinned = "
async fn f() {
    let limit = tokio::time::sleep(LIMIT);
    tokio::pin!(limit);
    tokio::select! { r = reqwest::get(U) => r, _ = &mut limit => stop() }
}
";
    quiet("timer-pinned", pinned);
    let given =
        "async fn f(limit: Pin<&mut Sleep>) { tokio::select! { r = reqwest::get(U) => r, _ = limit => stop() } }\n";
    quiet("timer-given", given);
    let other = "async fn f(done: Receiver<()>) { tokio::select! { r = reqwest::get(U) => r, _ = done => stop() } }\n";
    expect("timer-other", other, &[1]);
    let work = "
async fn f() {
    let work = async { loop { sleep(PAUSE).await; step().await } };
    tokio::select! { r = reqwest::get(U) => r, _ = work => stop() }
}
";
    expect("timer-work", work, &[4]);
}

#[test]
fn the_code_after_a_branch_is_not_limited() {
    let body = "
async fn f() {
    loop { tokio::select! { _ = every.tick() => { reqwest::get(U).await; } _ = sleep(LIMIT) => {} } }
}
";
    expect("branch-body", body, &[3]);
    let called = "
async fn load() { reqwest::get(U).await; }
async fn f() { loop { tokio::select! { _ = every.tick() => load().await, _ = sleep(LIMIT) => {} } } }
";
    expect("branch-call", called, &[2]);
}

#[test]
fn a_value_that_another_function_gets_and_gives_back() {
    let endpoint = "fn f() { let mut e = tonic::transport::Endpoint::from_static(U); e = tune(e); e.connect_lazy() }\n";
    quiet("given-endpoint", endpoint);
    quiet(
        "given-request",
        "fn f() { let mut r = ureq::get(U); r = tune(r); r.call(); }\n",
    );
    quiet(
        "given-builder",
        "fn f() { let mut b = reqwest::Client::builder(); tune(&mut b); b.build() }\n",
    );
    expect(
        "given-shown",
        "fn f() { let r = ureq::get(U); show(&r); r.call(); }\n",
        &[1],
    );
}

#[test]
fn requests_put_straight_into_a_set() {
    let spawned = "
async fn f() {
    let mut set = JoinSet::new();
    set.spawn(async move { reqwest::get(U).await });
    while let Ok(Some(r)) = timeout(LIMIT, set.join_next()).await {}
}
";
    quiet("set-spawn", spawned);
    let pushed = "
async fn f() {
    let set = FuturesUnordered::new();
    set.push(reqwest::get(U));
    timeout(LIMIT, set.collect::<Vec<_>>()).await
}
";
    quiet("set-push", pushed);
    let extended = "
async fn load(u: String) { reqwest::get(u).await; }
async fn f(us: Vec<String>) {
    let mut set = FuturesUnordered::new();
    set.extend(us.into_iter().map(load));
    timeout(LIMIT, set.collect::<Vec<_>>()).await
}
";
    quiet("set-extend", extended);
    expect(
        "set-free",
        &spawned.replace("timeout(LIMIT, set.join_next())", "set.join_next()"),
        &[4],
    );
}

#[test]
fn a_limit_on_a_value_that_holds_a_client() {
    let source = "
struct Api { client: reqwest::Client }
impl Api { fn new() -> Api { let client = reqwest::Client::new(); client.get(U).send(); Api { client } } }
fn market() { let mut market = Market::of(Api::new()); market = market.with_timeout(LIMIT); market.start(); }
";
    expect("held", source, &[3]);
    let own = "
struct Api { client: reqwest::Client, timeout: u64 }
impl Api {
    fn new() -> Api { Api { client: reqwest::Client::new(), timeout: 5 } }
    fn waits() -> Api { Api::new().with_timeout_secs(9) }
    fn with_timeout_secs(mut self, timeout: u64) -> Api { self.timeout = timeout; self }
}
";
    expect("own-setter", own, &[4]);
    let request = "
fn request(u: &str) -> Request { let r = ureq::get(u); r.clone().call(); r }
fn f() { let r = if A { request(U) } else { request(V) }; Ok(r).map(|r| r.timeout(LIMIT)); }
";
    quiet("returned", request);
}

#[test]
fn a_client_raced_with_a_timer_made_before() {
    let kept = "
async fn f() {
    let limit = sleep(LIMIT);
    pin!(limit);
    let client = reqwest::Client::new();
    tokio::select! { r = client.get(U).send() => r, _ = &mut limit => stop() }
}
";
    quiet("raced-client", kept);
}

#[test]
fn many_clients_are_read_quickly() {
    let limited = "let c = reqwest::Client::new(); c.get(U).timeout(LIMIT).send(); Api(c)";
    let one =
        |at: usize| format!("fn a{at}() -> Api {{ {limited} }}\nfn b{at}() -> Client {{ reqwest::Client::new() }}\n");
    let source: String = (0..1_500).map(one).collect();
    let started = std::time::Instant::now();
    assert_eq!(found("fast-clients", ALL, &[("src/lib.rs", &source)]).len(), 1_500);
    assert!(started.elapsed().as_secs() < 4, "took {:?}", started.elapsed());
}

fn quickly(name: &str, source: &str) {
    let started = std::time::Instant::now();
    quiet(name, source);
    assert!(started.elapsed().as_secs() < 2, "{name} took {:?}", started.elapsed());
}

#[test]
fn many_limits_are_read_quickly() {
    let nested = (0..120).fold("wait()".to_string(), |inner, at| {
        format!("async {{ q.push(timeout(LIMIT, async {{ {inner}; step{at}().await }})); }}")
    });
    let one = |at: usize| {
        let made = format!("fn new(a: u8) -> S{at} {{ S{at} }}");
        let with = format!("fn with(self, a: u8) -> S{at} {{ S{at}::new(a).with(a) }}");
        format!("struct S{at};\nimpl S{at} {{ {made}\n{with} }}\n")
    };
    let builders: String = (0..2_000).map(one).collect();
    quickly(
        "fast-builders",
        &format!("{builders}async fn f() {{ timeout(LIMIT, reqwest::get(U)).await }}\n"),
    );
    quickly(
        "fast-nested",
        &format!("async fn f() {{ let mut q = Vec::new(); {nested}.await }}\n"),
    );
    let pushes = "q.push(step()); ".repeat(2000);
    let reads = "q.len(); ".repeat(2000);
    let flat =
        format!("async fn f() {{ let mut q = Vec::new(); {pushes} timeout(LIMIT, async {{ {reads} }}).await }}\n");
    quickly("fast-flat", &flat);
    let steps: String = (0..2000)
        .rev()
        .map(|at| format!("r{} = r{at}.header(1, 2); ", at + 1))
        .collect();
    let names: String = (1..=2000).map(|at| format!("let mut r{at}; ")).collect();
    let back = format!("fn f() {{ let r0 = ureq::get(U); {names} {steps} r2000.timeout(LIMIT).call(); }}\n");
    quickly("fast-backwards", &back);
}
