use crate::typescript::missing_routes::code::{Expr, Module};
use std::rc::Rc;

pub const FRAMEWORKS: [&str; 8] = [
    "express",
    "fastify",
    "koa",
    "hono",
    "@hono/node-server",
    "@nestjs/core",
    "elysia",
    "h3",
];
const RUNTIMES: [&str; 2] = ["Bun", "Deno"];
const HTTP: [&str; 3] = ["http", "https", "http2"];
const CREATE: [&str; 2] = ["createServer", "createSecureServer"];
const MOCKS: [&str; 4] = ["msw", "miragejs", "axios-mock-adapter", "fetch-mock"];

fn package<'s>(source: &'s str, among: &[&str]) -> Option<&'s str> {
    let is_it = |name: &&str| source == *name || source.strip_prefix(*name).is_some_and(|sub| sub.starts_with('/'));
    among.iter().any(is_it).then_some(source)
}

fn is_from_http(module: &Module, value: &Expr, depth: usize) -> bool {
    let follows = |next: &Expr| depth < 8 && is_from_http(module, next, depth + 1);
    match value {
        Expr::Import(source, _) => HTTP.contains(&source.trim_start_matches("node:")),
        Expr::Var(index) => follows(&module.bindings[*index].value),
        Expr::Member(object, _) => follows(object),
        Expr::Choice(choice) => follows(&choice.then) || follows(&choice.otherwise),
        Expr::Either(left, right) => follows(left) || follows(right),
        _ => false,
    }
}

fn starts_a_server(module: &Module, callee: &Expr) -> bool {
    let name = match callee {
        Expr::Import(_, name) | Expr::Member(_, name) => name,
        Expr::Var(index) => &module.bindings[*index].name,
        _ => return false,
    };
    CREATE.contains(&name.as_str()) && is_from_http(module, callee, 0)
}

pub fn serves(module: &Rc<Module>) -> bool {
    let framework = module
        .imports
        .iter()
        .any(|source| package(source, &FRAMEWORKS).is_some());
    let is_runtime = |callee: &Expr| {
        let Expr::Member(of, name) = callee else { return false };
        name == "serve" && matches!(&**of, Expr::Global(global) if RUNTIMES.contains(&global.as_str()))
    };
    framework
        || module
            .calls
            .iter()
            .any(|call| is_runtime(&call.callee) || starts_a_server(module, &call.callee))
}

pub fn mocks(module: &Rc<Module>) -> bool {
    module.imports.iter().any(|source| package(source, &MOCKS).is_some())
}
