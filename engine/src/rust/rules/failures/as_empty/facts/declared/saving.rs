use crate::rust::rules::failures::as_empty::calls::{Called, store_of};
use crate::rust::rules::failures::as_empty::facts::declared::is_harmless;
use crate::rust::rules::per_item::queries::connection;
use crate::rust::rules::per_item::shape::chain;
use crate::rust::rules::support::{View, arguments, callee, receiver};
use crate::wording::verbs::Act;

const CHANGING: &[&str] = &["update", "delete", "replace", "merge", "truncate", "drop", "alter"];
const AROUND: &[&str] = &[
    "begin",
    "commit",
    "acquire",
    "transaction",
    "connection",
    "conn",
    "connect",
    "lock",
    "prepare",
    "prepare_cached",
    "map_err",
    "context",
    "with_context",
    "ok_or",
    "ok_or_else",
    "interact",
    "run",
    "call",
    "spawn_blocking",
    "to_string",
    "to_value",
    "to_vec",
    "try_into",
    "try_from",
];

fn changes_a_row(literal: &str) -> bool {
    let text = literal
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_ascii_lowercase()
        .replace('"', "");
    let text = text
        .trim_start_matches(['r', '#', '\\', '(', ' '])
        .replace("conflict(", "conflict (");
    let text = text.replace("on conflict (id) do update set", "");
    let mut words = text.split(|letter: char| !letter.is_alphanumeric() && letter != '_');
    let first = words.clone().find(|word| !word.is_empty()).unwrap_or_default();
    let is_statement = Act::of_sql(first).is_some() || first == "with" || first == "merge";
    is_statement && (is_harmless(&text) || words.any(|word| CHANGING.contains(&word)))
}

fn is_waited_for(view: &View, call: u32) -> bool {
    view.parent(call).is_some_and(|outer| match view.kind(outer) {
        "await_expression" | "try_expression" => true,
        "field_expression" => {
            let next = view.parent(outer).filter(|next| receiver(view, *next) == Some(call));
            next.and_then(|next| callee(view, next))
                .is_some_and(|name| name == "unwrap" || name == "expect")
        }
        _ => false,
    })
}

fn may_change_a_row(view: &View, call: u32) -> bool {
    let Some(name) = callee(view, call) else { return true };
    if is_harmless(name) {
        return true;
    }
    if store_of(view, call).is_some() {
        let act = Called::of(view, call).and_then(|called| called.act);
        return !matches!(act, Some(Act::Make | Act::Read));
    }
    let act = Act::of_name(name);
    if AROUND.contains(&name) || act == Some(Act::Read) || name.starts_with(char::is_uppercase) {
        return false;
    }
    let is_built = chain(view, call)
        .into_iter()
        .skip(1)
        .any(|link| store_of(view, link).is_some());
    let is_change = act.is_some_and(|act| act != Act::Make);
    let on_the_store = || arguments(view, call).iter().any(|given| connection(view, *given));
    !is_built && (is_change || is_waited_for(view, call) || on_the_store())
}

pub fn only_inserts(view: &View, body: u32) -> bool {
    view.below(body).all(|node| match view.kind(node) {
        "string_literal" | "raw_string_literal" => !changes_a_row(view.text(node)),
        "call_expression" => !may_change_a_row(view, node),
        _ => true,
    })
}
