//! `no-http-client-without-timeout` (#4511): a `reqwest` async client or a `ureq` agent built with no time limit, so a
//! server that stops answering keeps the request forever. `reqwest::blocking` clients are left out: they give up after
//! 30 seconds on their own.
use crate::engine::finding::Finding;
use crate::engine::source::SourceFile;
use crate::rust::rules::crates::{model_of, resolved};
use crate::rust::rules::support::{View, callee, in_test, report};

pub const ID: &str = "no-http-client-without-timeout";

/// Calls that hand back a finished client with the default settings.
const DEFAULTS: &[&str] = &[
    "reqwest::Client::new",
    "reqwest::Client::default",
    "ureq::agent",
    "ureq::Agent::new",
    "ureq::Agent::new_with_defaults",
];

/// Calls that start a builder, which gives a client at `.build()`.
const BUILDERS: &[&str] = &[
    "reqwest::Client::builder",
    "reqwest::ClientBuilder::new",
    "ureq::builder",
    "ureq::AgentBuilder::new",
    "ureq::Agent::config_builder",
];

pub struct ClientWithoutTimeout;

/// Whether the file anywhere calls a function or method that sets a time limit on work: `.timeout(..)`,
/// `.connect_timeout(..)`, `tokio::time::timeout(..)`, `timeout_at` and their like. A client or a wait in such a file
/// may get its limit there.
fn limits_time(view: &View) -> bool {
    let raced = view.all().any(|node| {
        let named = view.field(node, "macro").map(|name| view.text(name));
        view.kind(node) == "macro_invocation"
            && named.is_some_and(|name| name.ends_with("select"))
            && view.text(node).contains("sleep")
    });
    const IDLE: &[&str] = &["pool_idle_timeout", "http2_keep_alive_timeout", "tcp_user_timeout"];
    raced
        || view
            .all()
            .filter(|node| view.kind(*node) == "call_expression")
            .any(|call| {
                callee(view, call).is_some_and(|name| {
                    let limit = name.starts_with("timeout") || name.ends_with("_timeout");
                    limit && !IDLE.contains(&name)
                })
            })
}

/// The canonical path of the node, when it starts in `std` or in a dependency of the file's package.
fn declared(view: &View, node: u32) -> Option<String> {
    let path = resolved(view, node)?;
    let root = path.split("::").next()?;
    (root == "std" || model_of(view.file).dependency(root).is_some()).then_some(path)
}

/// Whether the builder chain that starts at `call` ends in `.build()` where it is written. A builder that is kept or
/// passed on may get its limit later.
fn built(view: &View, call: u32) -> bool {
    let mut at = call;
    loop {
        let Some(access) = view.parent(at).filter(|outer| view.kind(*outer) == "field_expression") else {
            return false;
        };
        let Some(next) = view
            .parent(access)
            .filter(|outer| view.kind(*outer) == "call_expression")
        else {
            return false;
        };
        if callee(view, next) == Some("build") {
            return true;
        }
        at = next;
    }
}

impl crate::engine::FileRule for ClientWithoutTimeout {
    fn id(&self) -> &'static str {
        ID
    }
    fn check(&self, file: &SourceFile, out: &mut Vec<Finding>) {
        if !file.text.contains("reqwest") && !file.text.contains("ureq") {
            return;
        }
        let view = View::of(file);
        if limits_time(&view) {
            return;
        }
        for call in view.all().filter(|node| view.kind(*node) == "call_expression") {
            let Some(path) = declared(&view, call) else { continue };
            let without = DEFAULTS.contains(&path.as_str()) || BUILDERS.contains(&path.as_str()) && built(&view, call);
            if without && !in_test(&view, call) {
                let message = format!(
                    "`{path}` here gives a client with no time limit, so a server that stops answering keeps the request \
                     forever. Set `.timeout(..)`, or `.connect_timeout(..)` and `.read_timeout(..)` for long downloads."
                );
                report(&view, call, ID, message, out);
            }
        }
    }
}
