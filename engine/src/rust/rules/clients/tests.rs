use super::HttpClientPerCall;
use crate::engine::FileRule;
use crate::rust::rules::marked::{check, check_silent};
use crate::rust::rules::per_item::tests::messages;

const DEPENDENCIES: &str = "actix-web = \"4\"\naxum = \"0.8\"\nclap = \"4\"\nfutures = \"0.3\"\nreqwest = \
    \"0.12\"\ntokio = \"1\"\nureq = \"3\"\nstructopt = \"0.3\"\n";

fn rule() -> Box<dyn FileRule> {
    Box::new(HttpClientPerCall::default())
}

#[test]
fn reports_a_client_built_where_code_runs_again_and_again() {
    check(
        rule,
        DEPENDENCIES,
        "clients-reported",
        include_str!("cases/reported.txt"),
    );
}

#[test]
fn leaves_a_client_that_is_built_once_or_differs_per_call() {
    check_silent(rule, DEPENDENCIES, "clients-silent", include_str!("cases/silent.txt"));
}

#[test]
fn tells_right_from_wrong_in_larger_files() {
    check(
        rule,
        DEPENDENCIES,
        "clients-realistic",
        include_str!("cases/realistic.txt"),
    );
}

#[test]
fn holds_for_what_a_review_found() {
    check(rule, DEPENDENCIES, "clients-review", include_str!("cases/review.txt"));
}

fn message(name: &str, source: &str) -> Vec<String> {
    messages(
        &HttpClientPerCall::default(),
        name,
        DEPENDENCIES,
        &[("src/a.rs", source)],
    )
}

#[test]
fn the_message_says_why_it_runs_again() {
    let ends = "so every request opens a new connection and repeats the TLS handshake. Build the client once, \
        keep it in a field, the application state or a `LazyLock`, and use that one.";
    let in_loop = "async fn all(urls: &[String]) { for url in urls { reqwest::Client::new().get(url).send().await; } }";
    let in_method = "impl Api { async fn user(&self) -> R { reqwest::Client::new().get(&self.url).send().await } }";
    let in_handler = "
async fn weather() -> String { reqwest::Client::new().get(URL).send().await.unwrap().text().await.unwrap() }
fn router() -> axum::Router { axum::Router::new().route(\"/weather\", axum::routing::get(weather)) }
";
    for (name, source, reason) in [
        ("client-loop", in_loop, "on every pass of the loop"),
        ("client-method", in_method, "on every call of the method `user`"),
        (
            "client-handler",
            in_handler,
            "on every request to the handler `weather`",
        ),
    ] {
        let expected = format!("`reqwest::Client::new` builds a client {reason}, {ends}");
        assert_eq!(message(name, source), vec![expected], "{name}");
    }
}

#[test]
fn the_message_names_the_caller_that_repeats_the_function() {
    let source = "
async fn status(url: &str) -> R { reqwest::Client::new().get(url).send().await }
async fn all(urls: &[String]) { for url in urls { status(url).await; } }
";
    let expected = "`reqwest::Client::new` builds a client on every call of `status`, which a loop calls, so every \
        request opens a new connection and repeats the TLS handshake. Build the client once, keep it in a field, the \
        application state or a `LazyLock`, and use that one.";
    assert_eq!(message("client-caller", source), vec![expected.to_string()]);
}

#[test]
fn a_ureq_shortcut_names_the_agent() {
    let source = "fn all(urls: &[String]) { for url in urls { ureq::get(url).call(); } }";
    let expected = "`ureq::get` builds a client on every pass of the loop, so every request opens a new connection and \
        repeats the TLS handshake. Build a `ureq::Agent` once, keep it in a field, the application state or a \
        `LazyLock`, and use that one.";
    assert_eq!(message("client-ureq", source), vec![expected.to_string()]);
}

#[test]
fn a_shortcut_is_named_as_what_it_is() {
    let source = "async fn all(urls: &[String]) { for url in urls { reqwest::get(url).await; } }";
    let expected = "`reqwest::get` builds a client on every pass of the loop, so every request opens a new \
        connection and repeats the TLS handshake. Build a `reqwest::Client` once, keep it in a field, the \
        application state or a `LazyLock`, and use that one.";
    assert_eq!(message("client-shortcut", source), vec![expected.to_string()]);
}
