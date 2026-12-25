mod callers;
mod covered;
mod reported;
mod silent;

use super::client::ClientWithoutTimeout;
use crate::engine::FileRule;
use crate::rust::rules::per_item::tests::run;

const DEPENDENCIES: &str = "reqwest = \"0.12\"\nureq = \"3\"\ntokio = \"1\"\n";

const ALL: &str = "reqwest = \"0.12\"\nureq = \"3\"\ntokio = \"1\"\ntonic = \"0.14\"\n";

fn found(name: &str, dependencies: &str, sources: &[(&str, &str)]) -> Vec<usize> {
    let rule = ClientWithoutTimeout::default();
    run(&rule, &format!("limits-{name}"), dependencies, sources)
        .into_iter()
        .map(|(_, line)| line)
        .collect()
}

fn quiet(name: &str, source: &str) {
    assert_eq!(
        found(name, ALL, &[("src/lib.rs", source)]),
        Vec::<usize>::new(),
        "{source}"
    );
}

fn expect(name: &str, source: &str, lines: &[usize]) {
    assert_eq!(found(name, ALL, &[("src/lib.rs", source)]), lines, "{source}");
}

fn lines(rule: &dyn FileRule, name: &str, dependencies: &str, source: &str) -> Vec<usize> {
    let sources = [("src/lib.rs", "mod a;\n"), ("src/a.rs", source)];
    run(rule, name, dependencies, &sources)
        .into_iter()
        .map(|(_, line)| line)
        .collect()
}

#[test]
fn reports_a_client_without_a_limit() {
    let source = "
use reqwest::Client;
fn defaults() -> Client {
    Client::new()
}
fn built(agent: &str) -> reqwest::Result<Client> {
    reqwest::ClientBuilder::new().user_agent(agent).pool_idle_timeout(None).build()
}
fn chain() {
    Client::builder().build().unwrap();
    ureq::agent().get(\"a\");
    ureq::Agent::config_builder().build();
}
";
    assert_eq!(
        lines(&ClientWithoutTimeout::default(), "client", DEPENDENCIES, source),
        vec![4, 7, 10, 11, 12]
    );
}

#[test]
fn accepts_a_client_that_may_get_a_limit() {
    let connect = "fn f() { reqwest::Client::builder().connect_timeout(LIMIT).build(); }\n";
    let per_request = "fn f(url: &str) { reqwest::Client::new().get(url).timeout(LIMIT).send(); }\n";
    let kept = "fn f() { let builder = reqwest::Client::builder(); finish(builder); }\n";
    let raced =
        "async fn f() { tokio::select! { _ = reqwest::Client::new().get(U).send() => {} _ = sleep(L) => {} } }\n";
    let blocking = "fn f() { reqwest::blocking::Client::new(); }\n";
    let in_test = "#[cfg(test)]\nmod tests {\n    fn f() { reqwest::Client::new(); }\n}\n";
    for (name, source) in [connect, per_request, kept, raced, blocking, in_test]
        .iter()
        .enumerate()
    {
        let found = lines(
            &ClientWithoutTimeout::default(),
            &format!("limited-{name}"),
            DEPENDENCIES,
            source,
        );
        assert_eq!(found, Vec::<usize>::new(), "{source}");
    }
    let other = "use reqwest::Client;\nfn f() { Client::new(); }\n";
    assert_eq!(
        lines(&ClientWithoutTimeout::default(), "absent", "", other),
        Vec::<usize>::new()
    );
}
