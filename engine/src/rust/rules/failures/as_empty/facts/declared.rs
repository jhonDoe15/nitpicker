use super::unique::made_tables;
use super::{Declared, Key};
use crate::rust::rules::failures::as_empty::calls::store_of;
use crate::rust::rules::failures::as_empty::harms::is_harmless;
use crate::rust::rules::per_item::graph::declared;
use crate::rust::rules::support::{View, callee};

const HELD: &[&str] = &["read", "lock", "write"];
const FAILS: &[&str] = &["query_row", "first", "load", "map_err"];
const REFUSED: &[&str] = &["unique", "duplicate", "already exists", "23505"];
const ON_FILES: &[&str] = &["fs::", "File::open", "OpenOptions"];

pub fn key_of(view: &View, function: u32) -> Option<Key> {
    let name = view.text(view.field(function, "name")?).to_string();
    let list = view.field(function, "parameters").map(|list| view.children(list).to_vec()).unwrap_or_default();
    let is_method = list.first().is_some_and(|first| view.kind(*first) == "self_parameter");
    let path = declared(view, function);
    Some(Key { path, name, count: list.len() - usize::from(is_method), is_method })
}

fn may_fail(view: &View, body: u32) -> bool {
    view.below(body).any(|node| match view.kind(node) {
        "try_expression" => true,
        "await_expression" => {
            let held = view.children(node).last().and_then(|inner| callee(view, *inner));
            !held.is_some_and(|name| HELD.contains(&name))
        }
        "macro_invocation" => {
            let name = view.field(node, "macro").map_or("", |name| view.text(name));
            name.starts_with("sqlx") || name.starts_with("query")
        }
        "call_expression" => {
            callee(view, node).is_some_and(|name| FAILS.contains(&name)) || store_of(view, node).is_some()
        }
        _ => false,
    })
}

fn is_of_a_trait(view: &View, function: u32) -> bool {
    let holder = view.parent(function).and_then(|list| view.parent(list));
    holder.is_some_and(|holder| view.kind(holder) == "trait_item" || view.field(holder, "trait").is_some())
}

fn keeps_other_rows(text: &str) -> bool {
    let bare: String = text.split(|letter: char| letter.is_whitespace() || letter == '"').collect();
    bare.contains("onconflict(id)") || !is_harmless(text) && !text.contains("update ")
}

pub fn declaration_of(view: &View, function: u32) -> Option<Declared> {
    let gives = view.field(function, "return_type").map_or("", |ty| view.text(ty));
    let body = view.field(function, "body");
    let text = body.map_or("", |body| view.text(body));
    let lower = text.to_ascii_lowercase();
    let on_files = ON_FILES.iter().any(|sign| text.contains(sign)) && !text.contains("query");
    Some(Declared {
        key: key_of(view, function)?,
        gives_result: gives.contains("Result"),
        is_of_a_trait: is_of_a_trait(view, function),
        cannot_fail: body.is_some_and(|body| on_files || !may_fail(view, body)),
        makes: made_tables(text),
        keeps_other_rows: keeps_other_rows(&lower),
        allows_duplicates: is_harmless(text) || REFUSED.iter().any(|sign| lower.contains(sign)),
    })
}
