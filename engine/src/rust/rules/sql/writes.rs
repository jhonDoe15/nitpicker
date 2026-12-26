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

const CHANGES: &[&str] = &[
    "execute",
    "execute_batch",
    "execute_many",
    "batch_execute",
    "insert",
    "copy_in",
];

const NAMES: usize = 4;
const WRAPS: &[&str] = &["AssertSqlSafe", "from", "new"];
const FORMATS: &[&str] = &["format", "concat", "formatcp", "concatcp", "formatdoc", "indoc"];

const VERBS: &[&str] = &[
    "insert", "update", "delete", "merge", "create", "alter", "drop", "truncate", "replace", "upsert",
];

pub fn writes(view: &View, call: u32, statement: Option<u32>) -> bool {
    let method = callee(view, call).unwrap_or_default();
    match statement.and_then(|node| literal_of(view, node)) {
        Some(text) => changes(&text),
        None => CHANGES.contains(&method) && !statement.is_some_and(|node| unseen(view, node)),
    }
}

pub fn literal_of(view: &View, node: u32) -> Option<String> {
    let mut links = chain(view, node);
    let base = *links.last()?;
    if view.kind(base) == "identifier" {
        let name = view.text(base);
        let holder = declaration(view, base, name).filter(|held| view.kind(*held) == "let_declaration");
        let value = holder
            .or_else(|| constant(view, name))
            .and_then(|held| view.field(held, "value"));
        if let Some(value) = value {
            links.extend(chain(view, value));
        }
    }
    links.into_iter().rev().find_map(|link| literal(view, link))
}

fn constant(view: &View, name: &str) -> Option<u32> {
    view.all().find(|node| {
        matches!(view.kind(*node), "const_item" | "static_item")
            && view.field(*node, "name").is_some_and(|found| view.text(found) == name)
    })
}

fn unseen(view: &View, node: u32) -> bool {
    chain(view, node).into_iter().any(|link| {
        let named = view
            .field(link, "macro")
            .is_some_and(|name| view.text(name).contains("file"));
        let given = if view.kind(link) == "call_expression" {
            arguments(view, link)
        } else {
            vec![link]
        };
        let elsewhere = given.first().is_some_and(|first| {
            let text = view.text(*first).trim_start_matches('&');
            let last = text.rsplit("::").next().unwrap_or_default();
            last.len() > 1 && last.chars().all(|letter| letter.is_ascii_uppercase() || letter == '_')
        });
        named || elsewhere
    })
}

fn is_text(view: &View, node: u32) -> bool {
    matches!(view.kind(node), "string_literal" | "raw_string_literal")
}

fn text_in(view: &View, link: u32) -> Option<u32> {
    match view.kind(link) {
        "string_literal" | "raw_string_literal" => Some(link),
        "macro_invocation" => {
            let name = view.field(link, "macro").map_or("", |name| view.text(name));
            view.below(link)
                .find(|node| !name.contains("file") && is_text(view, *node))
        }
        _ => None,
    }
}

fn formatted(view: &View, given: u32, names: usize) -> Option<String> {
    let base = *chain(view, given).last()?;
    if view.kind(base) == "identifier" {
        let held = declaration(view, base, view.text(base)).filter(|held| view.kind(*held) == "let_declaration")?;
        let is_kept = names > 0 && !view.text(held).starts_with("let mut ");
        return view
            .field(held, "value")
            .filter(|_| is_kept)
            .and_then(|value| formatted(view, value, names - 1));
    }
    if view.kind(base) == "call_expression" {
        let is_wrapper = callee(view, base).is_some_and(|name| WRAPS.contains(&name));
        return arguments(view, base)
            .first()
            .filter(|_| is_wrapper)
            .and_then(|inner| formatted(view, *inner, names));
    }
    if is_text(view, base) {
        return literal(view, base);
    }
    let name = view.field(base, "macro").map_or("", |name| view.text(name));
    let text = literal(view, base).filter(|_| FORMATS.contains(&name.rsplit("::").next().unwrap_or(name)))?;
    let start = without_comments(&text);
    let is_open = start.is_empty() || start.starts_with('{') && !start.starts_with("{{");
    (!is_open).then_some(text)
}

fn literal(view: &View, link: u32) -> Option<String> {
    let found = if view.kind(link) == "call_expression" {
        let given = arguments(view, link);
        let written = given.iter().copied().find(|node| is_text(view, *node));
        if written.is_none() {
            return given.iter().find_map(|node| formatted(view, *node, NAMES));
        }
        written
    } else {
        text_in(view, link)
    };
    found.map(|node| {
        view.text(node)
            .trim_start_matches(['r', '#'])
            .trim_start_matches('"')
            .to_string()
    })
}

fn without_comments(sql: &str) -> &str {
    let mut text = sql;
    loop {
        text = text.trim_start_matches(|letter: char| letter.is_whitespace() || letter == '(' || letter == '\\');
        if let Some(rest) = text.strip_prefix("--") {
            text = rest.split_once('\n').map_or("", |(_, after)| after);
        } else if let Some(rest) = text.strip_prefix("/*") {
            text = rest.split_once("*/").map_or("", |(_, after)| after);
        } else {
            return text;
        }
    }
}

fn changes(sql: &str) -> bool {
    let lower = without_comments(sql).to_ascii_lowercase();
    let mut words = lower
        .split(|letter: char| !letter.is_ascii_alphabetic())
        .filter(|word| !word.is_empty());
    match words.next() {
        Some("with") => {
            let words: Vec<&str> = words.collect();
            words.iter().enumerate().any(|(at, word)| {
                let locking = at > 0 && matches!(words[at - 1], "for" | "key");
                matches!(*word, "insert" | "delete" | "merge") || (*word == "update" && !locking)
            })
        }
        Some(first) => VERBS.contains(&first),
        None => false,
    }
}
