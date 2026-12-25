use super::{ALL, expect, found, quiet};

#[test]
fn a_request_with_the_default_client() {
    expect(
        "get",
        "async fn f(u: &str) -> R { reqwest::get(u).await?.text().await }\n",
        &[1],
    );
    expect(
        "get-import",
        "use reqwest::get;\nasync fn f(u: &str) -> R {\n    get(u).await\n}\n",
        &[3],
    );
    let later = "async fn f(u: &str) { let answer = reqwest::get(u); log(); answer.await; }\n";
    expect("get-later", later, &[1]);
}

#[test]
fn a_ureq_request_that_is_sent() {
    let source = "
fn read(u: &str) { ureq::get(u).call(); }
fn write(u: &str) { ureq::post(u).set(\"a\", \"b\").send_json(1); }
fn kept(u: &str) { let request = ureq::put(u); let request = request.set(\"a\", \"b\"); request.call(); }
fn assigned(u: &str) { let mut request = ureq::get(u); request = request.query(\"a\", \"b\"); request.call(); }
fn handed(u: &str) -> R { let answer = ureq::get(u).call()?; parse(answer) }
";
    expect("ureq", source, &[2, 3, 4, 5, 6]);
}

#[test]
fn a_request_that_a_function_of_the_file_leaves_unlimited() {
    let signed = "
fn sign(request: &mut Builder, key: &str) { request.headers_mut().insert(KEY, key); }
fn read(u: &str) { let mut request = ureq::get(u); sign(&mut request, KEY); request.call(); }
";
    expect("signed", signed, &[3]);
    let limited = signed.replace(
        "request.headers_mut().insert(KEY, key)",
        "*request = request.timeout(LIMIT)",
    );
    expect("signed-limited", &limited, &[]);
    expect(
        "signed-further",
        &signed.replace("request.headers_mut().insert(KEY, key)", "tune(request, key)"),
        &[],
    );
    let chained = "
struct Api;
impl Api {
    fn attach(request: Request, key: &str) -> Result<Request> { Ok(request.set(\"a\", key)) }
    fn read(u: &str) { Ok(ureq::get(u)).and_then(|request| Self::attach(request, KEY)).and_then(|request| Ok(request.call()?)) }
}
";
    expect("attached", chained, &[5]);
}

#[test]
fn an_endpoint_that_connects() {
    let source = "
use tonic::transport::{Channel, Endpoint};
async fn shared(a: String) { Endpoint::from_shared(a)?.connect().await }
async fn fixed() { Channel::from_static(\"http://orders\").connect().await }
fn lazy(a: String) { let endpoint = Endpoint::from_shared(a)?; let endpoint = endpoint.tcp_nodelay(true); endpoint.connect_lazy() }
fn built(a: Uri) { Channel::builder(a).connect_lazy() }
fn made(a: String) { tonic::transport::Endpoint::new(a)?.connect_lazy() }
fn handed(a: Uri) { let channel = Channel::builder(a).connect_lazy(); OrdersClient::new(channel) }
";
    expect("tonic", source, &[3, 4, 5, 6, 7, 8]);
}

#[test]
fn a_limit_on_something_else() {
    let waits = "
fn client() -> reqwest::Client { reqwest::Client::new() }
async fn next(r: &mut Receiver<u32>) { tokio::time::timeout(LIMIT, r.recv()).await }
";
    expect("channel", waits, &[2]);
    let pool = "
fn client() -> reqwest::Client { reqwest::Client::new() }
fn pool() { PgPoolOptions::new().acquire_timeout(LIMIT).idle_timeout(LIMIT).connect_lazy(U) }
";
    expect("pool", pool, &[2]);
    let looped = "
fn client() -> reqwest::Client { reqwest::Client::new() }
async fn work() { loop { tokio::select! { _ = tokio::time::sleep(PAUSE) => step(), _ = stop.cancelled() => break } } }
";
    expect("loop", looped, &[2]);
    let socket = "
fn client() -> reqwest::Client { reqwest::Client::new() }
fn open() { let s = TcpStream::connect_timeout(&a, LIMIT); }
";
    expect("socket", socket, &[2]);
    let tests = "
fn client() -> reqwest::Client { reqwest::Client::new() }
#[cfg(test)]
mod tests { fn f() { reqwest::Client::builder().timeout(LIMIT).build(); } }
";
    expect("tests", tests, &[2]);
}

#[test]
fn a_limit_on_another_client() {
    let source = "
use reqwest::Client;
fn slow() -> Client { Client::new() }
fn quick() -> Client { Client::builder().timeout(LIMIT).build().unwrap() }
fn both() {
    let quick = Client::builder().connect_timeout(LIMIT);
    let quick = quick.build();
    let slow = Client::new();
    slow.get(U).send();
}
";
    expect("another", source, &[3, 8]);
    let apart = "
fn with(limit: Duration) { reqwest::Client::builder().timeout(limit).build(); }
fn without() { reqwest::Client::new(); }
";
    expect("apart", apart, &[3]);
}

#[test]
fn a_limit_on_another_request() {
    let source = "
async fn limited(c: &reqwest::Client) { c.get(U).timeout(LIMIT).send().await }
async fn unlimited() { reqwest::Client::new().get(U).send().await }
async fn answer() { let a = reqwest::get(U).await?; tokio::time::timeout(LIMIT, a.text()).await }
async fn other() { reqwest::get(U).await?; tokio::time::timeout(LIMIT, save()).await }
";
    expect("request", source, &[3, 4, 5]);
}

#[test]
fn a_builder_kept_in_a_variable() {
    let source = "
fn kept() { let mut b = reqwest::Client::builder(); if proxied { b = b.proxy(p); } b.build() }
fn config() { let c = ureq::Agent::config_builder().http_status_as_error(false); c.build() }
";
    expect("kept", source, &[2, 3]);
}

#[test]
fn a_limit_that_is_turned_off() {
    expect(
        "off",
        "fn f() { ureq::Agent::config_builder().timeout_global(None).build(); }\n",
        &[1],
    );
}

#[test]
fn a_function_imported_under_another_name() {
    expect(
        "renamed",
        "use reqwest::get as fetch;\nasync fn f(u: &str) -> R { fetch(u).await }\n",
        &[2],
    );
}

#[test]
fn a_limit_only_in_a_test_or_around_a_namesake() {
    let tested = "
async fn read(u: &str) -> R { reqwest::get(u).await }
#[cfg(test)]
mod tests { async fn f() { timeout(LIMIT, read(U)).await } }
";
    expect("tested", tested, &[2]);
    let before = "
async fn read(u: &str) -> R { reqwest::get(u).await }
async fn all() { let a = read(U).await; timeout(LIMIT, save(a)).await }
";
    expect("before", before, &[2]);
    let namesakes = [
        ("src/lib.rs", "mod a;\nmod b;\n"),
        (
            "src/a.rs",
            "pub async fn read(u: &str) -> R { reqwest::get(u).await }\n",
        ),
        (
            "src/b.rs",
            "async fn read() -> R { file().await }\nasync fn all() { timeout(LIMIT, read()).await }\n",
        ),
    ];
    assert_eq!(found("namesakes", ALL, &namesakes), vec![1]);
}

#[test]
fn a_request_in_a_block_that_gives_something_else() {
    let number = "fn f() { let n = { let r = ureq::get(U); r.call(); 3 }; count(n); }\n";
    expect("block-number", number, &[1]);
    let posted = "
fn f(to: &mut File) {
    let item = match kind() { A => { let request = ureq::post(U); match request.send_empty() { Ok(_) => 1, Err(_) => 2 } } B => 3 };
    to_writer(to, item);
}
";
    expect("block-match", posted, &[3]);
    let connected = "
async fn f(pool: &mut Pool) {
    let head = if A { let e = tonic::transport::Endpoint::from_static(U); let c = e.connect().await?; Head::new(c) } else { none() };
    pool.push(head);
}
";
    expect("block-endpoint", connected, &[3]);
    quiet(
        "block-given",
        "fn f() { let mut r = { log(); ureq::post(U) }; r = tune(r); r.call(); }\n",
    );
    quiet(
        "block-branch",
        "fn f() { let mut r = if A { ureq::post(U) } else { ureq::get(U) }; r = tune(r); r.call(); }\n",
    );
}
