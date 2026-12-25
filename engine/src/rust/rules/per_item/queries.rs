use crate::rust::rules::crates::{dependency, model_of, resolved, resolved_type};
use crate::rust::rules::per_item::shape::chain;
use crate::rust::rules::support::{View, arguments, callee, declaration, receiver};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Library {
    Sqlx,
    Diesel,
    Postgres,
}

const SQLX: &[&str] = &[
    "execute",
    "execute_many",
    "fetch",
    "fetch_all",
    "fetch_one",
    "fetch_optional",
    "fetch_many",
];
const DIESEL: &[&str] = &["execute", "load", "first", "get_result", "get_results", "load_stream"];
const POSTGRES: &[&str] = &[
    "query",
    "query_one",
    "query_opt",
    "query_raw",
    "execute",
    "batch_execute",
];
const CONNECTIONS: &[&str] = &["conn", "con", "connection", "db", "tx", "trx"];

const CHANNELS: &[&str] = &["std::", "tokio::sync::", "flume::", "crossbeam"];
const POINTERS: &[&str] = &["Arc", "Rc", "Box"];

pub fn behind_locals(view: &View, node: u32) -> Vec<u32> {
    let mut links = chain(view, node);
    for _ in 0..3 {
        let Some(&base) = links.last() else { break };
        if view.kind(base) != "identifier" {
            break;
        }
        let held = declaration(view, base, view.text(base)).filter(|held| view.kind(*held) == "let_declaration");
        let Some(value) = held.and_then(|held| view.field(held, "value")) else {
            break;
        };
        links.extend(chain(view, value));
    }
    links
}

fn declared_type(view: &View, node: u32) -> Option<String> {
    let model = model_of(view.file);
    let written = match view.kind(node) {
        "identifier" => {
            let holder = declaration(view, node, view.text(node))?;
            match view.field(holder, "type") {
                Some(written) => written,
                None => return view.field(holder, "value").and_then(|value| made_by(view, value)),
            }
        }
        "field_expression" if view.field(node, "value").is_some_and(|on| view.text(on) == "self") => {
            let name = view.text(view.field(node, "field")?);
            let field = view.all().find(|id| {
                view.kind(*id) == "field_declaration"
                    && view.field(*id, "name").is_some_and(|found| view.text(found) == name)
            })?;
            view.field(field, "type")?
        }
        _ => return None,
    };
    let mut written = written;
    while view.kind(written) == "reference_type" || view.kind(written) == "generic_type" {
        let outer = view.field(written, "type")?;
        let holder = view.text(outer).rsplit("::").next().unwrap_or_default();
        let pointer = view.kind(written) == "generic_type" && POINTERS.contains(&holder);
        written = if pointer {
            let arguments = view.field(written, "type_arguments")?;
            *view.children(arguments).first()?
        } else {
            outer
        };
    }
    let spelled = view.text(written);
    resolved_type(view, &model, written).or_else(|| spelled.contains("::").then(|| spelled.to_string()))
}

fn made_by(view: &View, value: u32) -> Option<String> {
    chain(view, value).iter().find_map(|link| {
        (view.kind(*link) == "call_expression")
            .then(|| resolved(view, *link))
            .flatten()
    })
}

pub fn connection(view: &View, argument: u32) -> bool {
    let mut at = argument;
    while matches!(view.kind(at), "reference_expression" | "unary_expression") {
        let Some(inner) = view.children(at).last() else { break };
        at = *inner;
    }
    if view.text(at).contains("pool.get()") {
        return true;
    }
    let name = match view.kind(at) {
        "identifier" => view.text(at),
        "field_expression" => view.field(at, "field").map_or("", |field| view.text(field)),
        _ => return false,
    };
    let held = declared_type(view, at).unwrap_or_default();
    let channel = CHANNELS.iter().any(|prefix| held.starts_with(prefix));
    held.ends_with("Connection") || !channel && (CONNECTIONS.contains(&name) || name.ends_with("_conn"))
}

pub fn queried(view: &View, link: u32) -> bool {
    let head = view.field(link, "function").or_else(|| view.field(link, "macro"));
    head.filter(|head| view.kind(*head) != "field_expression")
        .is_some_and(|head| {
            view.text(head).starts_with("sqlx::query")
                || resolved(view, link).is_some_and(|path| path.starts_with("sqlx::query"))
        })
}

pub fn library(view: &View, call: u32) -> Option<Library> {
    let name = callee(view, call)?;
    let on = receiver(view, call)?;
    let given = arguments(view, call);
    if SQLX.contains(&name) && behind_locals(view, on).into_iter().any(|link| queried(view, link)) {
        return Some(Library::Sqlx);
    }
    let diesel = || dependency(view, "diesel").is_some() || dependency(view, "diesel-async").is_some();
    if DIESEL.contains(&name) && given.len() == 1 && connection(view, given[0]) && diesel() {
        return Some(Library::Diesel);
    }
    if !POSTGRES.contains(&name) || given.is_empty() {
        return None;
    }
    let links = behind_locals(view, on);
    let held = links
        .into_iter()
        .find_map(|link| declared_type(view, link))
        .unwrap_or_default();
    (held.starts_with("tokio_postgres::") || held.starts_with("postgres::")).then_some(Library::Postgres)
}
