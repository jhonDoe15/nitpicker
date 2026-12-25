use crate::rust::rules::per_item::batch::{Statement, sql};
use crate::rust::rules::per_item::queries::behind_locals;
use crate::rust::rules::support::{View, callee, calls, receiver};

const NARROWED: &[&str] = &["filter", "find"];
const WRITES: &[&str] = &["insert_into", "insert_or_ignore_into", "delete", "update"];
const LOCKS: &[&str] = &["for_update", "for_no_key_update", "for_share", "for_key_share"];
const UNLIKE: &[&str] = &[
    "limit",
    "offset",
    "for_update",
    "for_no_key_update",
    "skip_locked",
    "gt",
    "ge",
    "lt",
    "le",
    "like",
    "ilike",
    "between",
    "eq_any",
    "ne_all",
    "do_update",
    "ne",
    "or_filter",
    "is_distinct_from",
];

fn names<'f>(view: &View<'f>, node: u32) -> Vec<&'f str> {
    calls(view, node)
        .into_iter()
        .filter_map(|call| callee(view, call))
        .collect()
}

fn keyed(names: &[&str]) -> bool {
    let equal = names.contains(&"eq") || names.contains(&"find");
    equal && names.iter().any(|name| NARROWED.contains(name))
}

pub fn plain(view: &View, call: u32) -> Option<String> {
    let links = behind_locals(view, receiver(view, call)?);
    let text = links
        .iter()
        .map(|link| view.text(*link))
        .find(|text| text.contains("::table"))?;
    let table = text
        .split("::table")
        .next()?
        .rsplit(|letter: char| !letter.is_alphanumeric() && letter != '_')
        .next()?;
    let found: Vec<&str> = links.iter().flat_map(|link| names(view, *link)).collect();
    let verb = match found.iter().find(|name| WRITES.contains(name)) {
        Some(&"delete") => "delete from",
        Some(&"update") => "update",
        Some(_) => "insert into",
        None => "select row from",
    };
    let locks = found.iter().any(|name| LOCKS.contains(name));
    Some(format!("{verb} {table}{}", if locks { " for update " } else { " " }))
}

pub fn shape(view: &View, call: u32, on: u32) -> Option<Statement> {
    let last = callee(view, call)?;
    let links = behind_locals(view, on);
    let found: Vec<&str> = links.iter().flat_map(|link| names(view, *link)).collect();
    let marker = plain(view, call).is_some_and(|written| sql::marks_progress(&written));
    if marker || found.iter().any(|name| UNLIKE.contains(name)) {
        return None;
    }
    if found.contains(&"insert_into") || found.contains(&"insert_or_ignore_into") {
        return found.contains(&"values").then_some(Statement::Insert);
    }
    if found.contains(&"delete") {
        return keyed(&found).then_some(Statement::Change);
    }
    let ordered = last == "first" && found.iter().any(|name| name.starts_with("order"));
    let reads = !ordered && last != "execute" && !found.contains(&"update") && !found.contains(&"sql_query");
    (reads && keyed(&found)).then_some(Statement::Lookup)
}
