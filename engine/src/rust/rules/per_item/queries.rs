use crate::rust::rules::crates::{dependency, model_of, resolved, resolved_type};
use crate::rust::rules::per_item::chain;
use crate::rust::rules::support::{View, arguments, callee, declaration, receiver};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Query,
    Request,
}

const SQLX: &[&str] = &["execute", "execute_many", "fetch", "fetch_all", "fetch_one", "fetch_optional", "fetch_many"];
const DIESEL: &[&str] = &["execute", "load", "first", "get_result", "get_results", "load_stream"];
const POSTGRES: &[&str] = &["query", "query_one", "query_opt", "query_raw", "execute", "batch_execute"];
const CONNECTIONS: &[&str] = &["conn", "con", "connection", "db", "tx", "trx"];

fn root_starts(view: &View, call: u32, prefix: &str) -> bool {
    chain(view, call).iter().any(|link| {
        matches!(view.kind(*link), "call_expression" | "macro_invocation")
            && resolved(view, *link).is_some_and(|path| path.starts_with(prefix))
    })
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
        written = view.field(written, "type")?;
    }
    resolved_type(view, &model, written)
}

fn made_by(view: &View, value: u32) -> Option<String> {
    chain(view, value).iter().find_map(|link| {
        (view.kind(*link) == "call_expression").then(|| resolved(view, *link)).flatten()
    })
}

fn connection(view: &View, argument: u32) -> bool {
    let mut at = argument;
    while matches!(view.kind(at), "reference_expression" | "unary_expression") {
        let Some(inner) = view.children(at).last() else { break };
        at = *inner;
    }
    let name = match view.kind(at) {
        "identifier" => view.text(at),
        "field_expression" => view.field(at, "field").map_or("", |field| view.text(field)),
        _ => return false,
    };
    CONNECTIONS.contains(&name)
        || name.ends_with("_conn")
        || declared_type(view, at).is_some_and(|path| path.ends_with("Connection"))
}

pub fn kind(view: &View, call: u32) -> Option<Kind> {
    if resolved(view, call).as_deref() == Some("reqwest::get") {
        return Some(Kind::Request);
    }
    let name = callee(view, call)?;
    let on = receiver(view, call)?;
    let given = arguments(view, call);
    if SQLX.contains(&name) && root_starts(view, on, "sqlx::query") {
        return Some(Kind::Query);
    }
    let diesel = || dependency(view, "diesel").is_some() || dependency(view, "diesel-async").is_some();
    if DIESEL.contains(&name) && given.len() == 1 && connection(view, given[0]) && diesel() {
        return Some(Kind::Query);
    }
    let base = chain(view, on).last().copied()?;
    let holder = chain(view, on).into_iter().find(|link| declared_type(view, *link).is_some()).unwrap_or(base);
    let held = declared_type(view, holder).unwrap_or_default();
    let postgres = held.starts_with("tokio_postgres::") || held.starts_with("postgres::");
    if POSTGRES.contains(&name) && !given.is_empty() && postgres {
        return Some(Kind::Query);
    }
    let client = held.starts_with("reqwest::") || root_starts(view, on, "reqwest::");
    (name == "send" && given.is_empty() && client).then_some(Kind::Request)
}
