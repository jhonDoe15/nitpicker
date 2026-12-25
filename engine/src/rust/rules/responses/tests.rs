use super::UncheckedResponseJson;
use crate::rust::rules::per_item::tests::run;

const REQWEST: &str = "tokio = \"1\"\nreqwest = \"0.12\"\nserde = \"1\"\nserde_json = \"1\"\n";

const TYPES: &str = "
use serde::Deserialize;
#[derive(Deserialize)]
pub struct User { pub id: u64, pub email: String }
#[derive(Deserialize)]
pub struct Page { pub users: Vec<User>, pub next: Option<String> }
#[derive(Deserialize)]
pub struct Reply { pub data: Option<User>, pub error: Option<String> }
#[derive(Deserialize)]
pub struct Rpc { pub result: u64 }
#[derive(Deserialize)]
pub struct Login { pub info: Option<Info> }
#[derive(Deserialize)]
pub struct Info { pub auth: u8 }
#[derive(Deserialize)]
#[serde(untagged)]
pub enum Either { Good(User), Bad { reason: String } }
#[derive(Deserialize)]
pub struct Renamed { #[serde(rename = \"errorMessage\")] pub text: Option<String>, pub id: u64 }
#[derive(Deserialize)]
pub struct Flat { #[serde(flatten)] pub rest: Page }
pub struct Custom { pub id: u64 }
#[derive(Deserialize)]
pub struct Deep { pub head: Box<crate::other::Head> }
#[derive(Deserialize)]
pub struct Alias { #[serde(alias = \"error\")] pub text: Option<String>, pub id: u64 }
";

const OTHER: &str = "
#[derive(serde::Deserialize)]
pub struct Head { pub error_code: i32 }
pub struct Client { inner: reqwest::Client }
";

fn found(name: &str, dependencies: &str, body: &str) -> Vec<usize> {
    let source = format!("use crate::types::*;\n{body}");
    let sources = [
        ("src/lib.rs", "mod a;\nmod types;\nmod other;\n"),
        ("src/other.rs", OTHER),
        ("src/types.rs", TYPES),
        ("src/a.rs", source.as_str()),
    ];
    run(
        &UncheckedResponseJson,
        &format!("responses-{name}"),
        dependencies,
        &sources,
    )
    .into_iter()
    .map(|(_, line)| line - 1)
    .collect()
}

fn lines(name: &str, body: &str) -> Vec<usize> {
    found(name, REQWEST, body)
}

fn silent(name: &str, bodies: &[&str]) {
    for (at, body) in bodies.iter().enumerate() {
        assert_eq!(lines(&format!("{name}-{at}"), body), Vec::<usize>::new(), "{body}");
    }
}

#[test]
fn reports_each_way_to_send_a_request() {
    let source = "async fn a(c: &reqwest::Client) -> R<()> { let u: User = c.get(U).send().await?.json().await?; }
async fn b() -> R<()> { let u: User = reqwest::get(U).await?.json().await?; }
fn c() -> R<()> { let u: User = reqwest::blocking::Client::new().get(U).send()?.json()?; }
fn d() -> R<()> { let u: User = reqwest::blocking::get(U)?.json()?; }
async fn e(c: reqwest::Client, r: reqwest::Request) -> R<()> { let u: User = c.execute(r).await?.json().await?; }
async fn f(r: reqwest::RequestBuilder) -> R<()> { let u: User = r.bearer_auth(T).send().await?.json().await?; }
async fn g(c: &reqwest::Client) -> R<()> { let r = c.post(U).json(&B); let u: User = r.send().await?.json().await?; }
fn request() -> reqwest::RequestBuilder { todo!() }
async fn i() -> R<()> { let u: User = request().send().await?.json().await?; }
async fn j(c: &reqwest::Client) -> R<()> { let r = tokio::time::timeout(D, c.get(U).send()).await??; let u: User = r.json().await?; }
async fn k(c: &reqwest::Client) -> R<()> { let r = match c.get(U).send().await { Ok(r) => r, Err(e) => return Err(e.into()) }; let u: User = r.json().await?; }
";
    assert_eq!(lines("ways", source), vec![1, 2, 3, 4, 5, 6, 7, 9, 10, 11]);
}

#[test]
fn reports_a_response_held_in_a_binding() {
    let source = "async fn a(c: &reqwest::Client) -> R<()> {
    let sent = c.get(U).send().await;
    let response = sent.map_err(Failed)?;
    let page = response.json::<Page>().await.context(\"page\")?;
}
async fn b(c: &reqwest::Client) -> R<User> {
    match c.get(U).send().await {
        Ok(response) => response.json::<User>().await.map_err(Failed),
        Err(error) => Err(error.into()),
    }
}
";
    assert_eq!(lines("held", source), vec![4, 8]);
}

#[test]
fn reads_the_type_the_body_is_decoded_as() {
    let source = "async fn a(c: &reqwest::Client) -> Result<User, E> { Ok(c.get(U).send().await?.json().await?) }
async fn b(c: &reqwest::Client) -> reqwest::Result<User> { c.get(U).send().await?.json().await }
async fn c(c: &reqwest::Client) -> Vec<User> { c.get(U).send().await.unwrap().json().await.unwrap() }
async fn d(c: &reqwest::Client) -> R<()> { let u: Vec<Reply> = c.get(U).send().await?.json().await?; }
async fn e(c: &reqwest::Client) -> R<()> { let u: HashMap<String, f64> = c.get(U).send().await?.json().await?; }
async fn f(c: &reqwest::Client) -> R<()> { let u: Option<User> = c.get(U).send().await?.json().await?; }
async fn g(c: &reqwest::Client) -> R<String> { return Ok(c.get(U).send().await?.json::<User>().await?.email); }
";
    assert_eq!(lines("types", source), vec![1, 2, 3, 4, 5, 6, 7]);
}

#[test]
fn accepts_a_response_whose_status_may_be_read() {
    silent(
        "status",
        &[
            "async fn a(c: &reqwest::Client) -> R<()> { let u: User = c.get(U).send().await?.error_for_status()?.json().await?; }",
            "async fn a(c: &reqwest::Client) -> R<()> { let r = c.get(U).send().await?; if !r.status().is_success() { bail!(E) } let u: User = r.json().await?; }",
            "async fn a(c: &reqwest::Client) -> R<()> { let r = c.get(U).send().await?; check(&r)?; let u: User = r.json().await?; }",
            "async fn a(c: &reqwest::Client) -> R<()> { let r = c.get(U).send().await?; info!(\"{r:?}\"); let u: User = r.json().await?; }",
            "async fn a(c: &reqwest::Client) -> R<()> { let r = checked(c.get(U).send().await?)?; let u: User = r.json().await?; }",
            "async fn a(r: reqwest::Response) -> R<()> { let u: User = r.json().await?; }",
            "async fn a(c: &reqwest::Client) -> R<User> { match c.get(U).send().await { Ok(r) if r.status() == 200 => r.json::<User>().await, Ok(r) => Err(r.json::<User>().await?), Err(e) => Err(e) } }",
            "async fn a(c: &reqwest::Client) -> R<()> { match c.get(U).send().await { Ok(r) if !r.status().is_success() => fail(), other => { let u: User = other?.json().await?; } } }",
        ],
    );
}

#[test]
fn accepts_a_type_that_can_hold_an_error() {
    let one = |target: &str| {
        format!(
            "async fn a(c: &reqwest::Client) -> R<()> {{ let u: {target} = c.get(U).send().await?.json().await?; }}"
        )
    };
    let targets = [
        "Reply",
        "Rpc",
        "Login",
        "Either",
        "Renamed",
        "Flat",
        "Custom",
        "Deep",
        "Alias",
        "Missing",
        "serde_json::Value",
        "HashMap<String, serde_json::Value>",
        "HashMap<String, String>",
        "_",
        "(User, User)",
    ];
    let bodies: Vec<String> = targets.iter().map(|target| one(target)).collect();
    silent("envelope", &bodies.iter().map(String::as_str).collect::<Vec<_>>());
}

#[test]
fn accepts_a_decode_error_that_is_dropped() {
    silent(
        "dropped",
        &[
            "async fn a(c: &reqwest::Client) -> R<()> { if let Ok(u) = c.get(U).send().await?.json::<User>().await { show(u) } }",
            "async fn a(c: &reqwest::Client) -> Option<User> { c.get(U).send().await.ok()?.json::<User>().await.ok() }",
            "async fn a(c: &reqwest::Client) -> R<()> { let u = c.get(U).send().await?.json::<Page>().await.unwrap_or_default(); }",
        ],
    );
}

#[test]
fn accepts_other_clients_and_test_code() {
    silent(
        "others",
        &[
            "async fn a(c: &crate::api::Api) -> R<()> { let u: User = c.get(U).send().await?.json().await?; }",
            "use crate::other::Client;\nasync fn a(c: &Client) -> R<()> { let u: User = c.get(U).send().await?.json().await?; }",
            "use crate::other::Client;\nstruct S { http: Client }\nimpl S { async fn a(&self) -> R<()> { let u: User = self.http.get(U).send().await?.json().await?; } }",
            "async fn a() -> R<()> { let u: User = gloo_net::http::Request::get(U).send().await?.json().await?; }",
            "#[cfg(test)]\nmod tests { async fn a(c: &reqwest::Client) { let u: User = c.get(U).send().await.unwrap().json().await.unwrap(); } }",
        ],
    );
    let source = "async fn a(&self) -> R<()> { let u: User = self.client.get(U).send().await?.json().await?; }";
    assert_eq!(lines("plain", source), vec![1]);
    let layered = format!("{REQWEST}reqwest-middleware = \"0.4\"\n");
    assert_eq!(found("layered", &layered, source), Vec::<usize>::new());
    assert_eq!(found("absent", "serde = \"1\"\n", source), Vec::<usize>::new());
}

#[test]
fn reads_the_keys_taken_from_a_json_value() {
    let one = |rest: &str| {
        format!(
            "use serde_json::Value;\nasync fn a(c: &reqwest::Client) -> R<()> {{ let v: Value = c.get(U).send().await?.json().await?; {rest} }}"
        )
    };
    for (at, rest) in [
        "show(v[\"token\"].as_str());",
        "let t = v.get(\"token\")?; show(v.pointer(\"/a/0\"));",
    ]
    .iter()
    .enumerate()
    {
        assert_eq!(lines(&format!("keys-{at}"), &one(rest)), vec![2], "{rest}");
    }
    let quiet = [
        "",
        "show(&v);",
        "Ok(v)",
        "show(v[\"token\"].as_str(), v[\"error\"].as_str());",
        "show(v.pointer(\"/error/message\"));",
        "show(v[name]);",
        "show(v[\"data\"][\"errors\"].as_array());",
        "let d = v.get(\"data\")?; show(d.get(\"error\"));",
        "show(v[\"result\"].as_str());",
    ];
    let bodies: Vec<String> = quiet.iter().map(|rest| one(rest)).collect();
    silent("loose", &bodies.iter().map(String::as_str).collect::<Vec<_>>());
}
