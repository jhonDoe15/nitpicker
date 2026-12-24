//! `forms/server-code.mts`: whether a file shows that it runs on a server and never in a browser.
use crate::typescript::rules::Context;
use crate::typescript::rules::module_values::loaded_modules;
use crate::typescript::rules::support::view::{Node, View};
use regex::Regex;
use std::sync::LazyLock;

const SERVER_MODULES: [&str; 14] = [
    "@nestjs/core", "express", "fastify", "hono", "koa", "@hapi/hapi", "restify", "@adonisjs/core", "@feathersjs/feathers", "@apollo/server",
    "graphql-yoga", "elysia", "h3", "server-only",
];
const RUNTIME_GLOBALS: [&str; 6] = ["process", "window", "document", "navigator", "self", "importScripts"];
static NODE_ONLY: LazyLock<Regex> =
    LazyLock::new(|| Regex::new("^(?:node:)?(?:fs|https?|http2|net|tls|dns|child_process|cluster|worker_threads|async_hooks|os)(?:/|$)").expect("node modules"));
static SERVER_PATH: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?:^|/)(?:app/(?:.+/)?route\.[jt]s$|pages/api/)").expect("server paths"));

fn has_directive(program: Node, directive: &str) -> bool {
    let is_directive = |statement: &Node| statement.is("ExpressionStatement") && statement.text("directive").as_deref() == Some(directive);
    program.nodes("body").iter().any(is_directive)
}

/// `testsWhereItRuns`: code that asks for its runtime, `typeof window`, is also loaded in a browser.
fn tests_where_it_runs(view: &View) -> bool {
    let is_runtime = |name: Option<Node>| name.and_then(|name| name.name()).is_some_and(|name| RUNTIME_GLOBALS.contains(&name.as_ref()));
    view.nodes().any(|node| node.is("UnaryExpression") && node.text("operator").as_deref() == Some("typeof") && is_runtime(node.node("argument")))
}

pub fn is_server_code(context: &Context) -> bool {
    let Some((view, scopes)) = context.estree else { return false };
    let program = view.program();
    let on_server = |module: &String| SERVER_MODULES.contains(&module.as_str()) || NODE_ONLY.is_match(module);
    !has_directive(program, "use client")
        && (has_directive(program, "use server") || SERVER_PATH.is_match(context.display()) || (loaded_modules(scopes, program).iter().any(on_server) && !tests_where_it_runs(view)))
}
