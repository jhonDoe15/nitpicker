use crate::rust::rules::per_item::shape::chain;
use crate::rust::rules::support::{View, arguments, callee, declaration};

pub const RUNS: &[&str] = &[
    "execute",
    "execute_batch",
    "execute_many",
    "batch_execute",
    "fetch",
    "fetch_all",
    "fetch_one",
    "fetch_optional",
    "fetch_many",
    "query",
    "query_one",
    "query_opt",
    "query_raw",
    "query_row",
    "query_map",
    "prepare",
    "prepare_cached",
    "insert",
    "copy_in",
];

const CHANGES: &[&str] = &["execute", "execute_batch", "execute_many", "batch_execute", "insert", "copy_in"];

const VERBS: &[&str] =
    &["insert", "update", "delete", "merge", "create", "alter", "drop", "truncate", "replace", "upsert"];

pub fn writes(view: &View, call: u32, statement: Option<u32>) -> bool {
    let method = callee(view, call).unwrap_or_default();
    match statement.and_then(|node| sql(view, node)) {
        Some(text) => changes(&text),
        None => CHANGES.contains(&method),
    }
}

fn sql(view: &View, node: u32) -> Option<String> {
    let mut links = chain(view, node);
    let base = *links.last()?;
    if view.kind(base) == "identifier" {
        let holder = declaration(view, base, view.text(base)).filter(|held| view.kind(*held) == "let_declaration");
        if let Some(value) = holder.and_then(|held| view.field(held, "value")) {
            links.extend(chain(view, value));
        }
    }
    links.into_iter().rev().find_map(|link| literal(view, link))
}

fn literal(view: &View, link: u32) -> Option<String> {
    let candidates: Vec<u32> = match view.kind(link) {
        "string_literal" | "raw_string_literal" => vec![link],
        "call_expression" => arguments(view, link),
        "macro_invocation" => {
            let name = view.field(link, "macro").map_or("", |name| view.text(name));
            if name.contains("file") {
                return None;
            }
            view.below(link).collect()
        }
        _ => return None,
    };
    let found =
        candidates.into_iter().find(|node| matches!(view.kind(*node), "string_literal" | "raw_string_literal"))?;
    let text = view.text(found);
    Some(text.trim_start_matches(['r', '#']).trim_start_matches('"').to_string())
}

fn changes(sql: &str) -> bool {
    let mut text = sql;
    loop {
        text = text.trim_start_matches(|letter: char| letter.is_whitespace() || letter == '(' || letter == '\\');
        if let Some(rest) = text.strip_prefix("--") {
            text = rest.split_once('\n').map_or("", |(_, after)| after);
        } else if let Some(rest) = text.strip_prefix("/*") {
            text = rest.split_once("*/").map_or("", |(_, after)| after);
        } else {
            break;
        }
    }
    let lower = text.to_ascii_lowercase();
    let mut words = lower.split(|letter: char| !letter.is_ascii_alphabetic()).filter(|word| !word.is_empty());
    match words.next() {
        Some("with") => words.any(|word| matches!(word, "insert" | "update" | "delete" | "merge")),
        Some(first) => VERBS.contains(&first),
        None => false,
    }
}
