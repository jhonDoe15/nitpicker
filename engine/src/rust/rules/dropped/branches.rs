//! The branches taken on a failure: which of them do nothing with it, and which have already told of it.
use crate::rust::rules::support::{View, callee, receiver};

const FAILURE_LOGS: &[&str] = &["error", "warn", "eprint", "eprintln"];
const KEEPING: &[&str] = &["push", "push_back", "insert"];
const FAILURES: &[&str] = &[
    "error",
    "failure",
    "failed",
    "duplicate",
    "problem",
    "conflict",
    "invalid",
    "rejected",
];

pub fn empty(view: &View, node: u32) -> bool {
    match view.kind(node) {
        "block" => view.children(node).is_empty(),
        "unit_expression" => true,
        _ => false,
    }
}

fn compact(view: &View, node: Option<u32>) -> String {
    node.map(|node| view.text(node).split_whitespace().collect())
        .unwrap_or_default()
}

fn pattern_of(view: &View, holder: u32) -> String {
    compact(view, view.field(holder, "pattern"))
}

/// Whether a pattern takes every error: `_`, or `Err` around a name that is not a constant.
fn takes_every_error(pattern: &str) -> bool {
    let binds = |name: &str| {
        name == ".."
            || (name.starts_with(|first: char| first == '_' || first.is_lowercase())
                && name.chars().all(|letter| letter.is_alphanumeric() || letter == '_'))
    };
    pattern == "_"
        || pattern
            .strip_prefix("Err(")
            .and_then(|rest| rest.strip_suffix(')'))
            .is_some_and(binds)
}

/// The first arm of a `match` that takes every error is empty and reads nothing of it.
pub fn silent_arm(view: &View, matched: u32) -> bool {
    let Some(block) = view.field(matched, "body") else {
        return false;
    };
    let arms: Vec<u32> = view
        .children(block)
        .iter()
        .copied()
        .filter(|arm| view.kind(*arm) == "match_arm")
        .collect();
    let succeeds = arms.iter().any(|arm| pattern_of(view, *arm).starts_with("Ok("));
    let catch_all = arms.iter().find(|arm| takes_every_error(&pattern_of(view, **arm)));
    succeeds
        && catch_all.is_some_and(|arm| {
            let pattern = pattern_of(view, *arm);
            let unnamed = pattern == "_" || pattern.starts_with("Err(_") || pattern == "Err(..)";
            unnamed && view.field(*arm, "value").is_some_and(|value| empty(view, value))
        })
}

/// An `if` that does nothing with the failure it tests for.
pub fn idle_if(view: &View, condition: u32) -> Option<u32> {
    let holder = view
        .parent(condition)
        .filter(|holder| view.kind(*holder) == "if_expression")?;
    let idle = view
        .field(holder, "consequence")
        .is_some_and(|block| empty(view, block))
        && view.field(holder, "alternative").is_none();
    idle.then(|| {
        view.parent(holder)
            .filter(|statement| view.kind(*statement) == "expression_statement")
            .unwrap_or(holder)
    })
}

/// An `if let` with an empty body, on the failure it does not read or on the success alone.
pub fn idle_let(view: &View, condition: u32) -> Option<u32> {
    let pattern = pattern_of(view, condition);
    let unread = pattern.starts_with("Ok(")
        || pattern
            .strip_prefix("Err(")
            .is_some_and(|rest| rest.starts_with('_') || rest.starts_with(".."));
    idle_if(view, condition).filter(|_| unread)
}

/// Whether a block runs only because something failed.
fn failure_block(view: &View, block: u32) -> bool {
    let Some(holder) = view.parent(block) else {
        return false;
    };
    match view.kind(holder) {
        "match_arm" => pattern_of(view, holder).starts_with("Err("),
        "if_expression" if view.field(holder, "consequence") == Some(block) => view
            .field(holder, "condition")
            .is_some_and(|condition| match view.kind(condition) {
                "let_condition" => pattern_of(view, condition).starts_with("Err("),
                "call_expression" => callee(view, condition) == Some("is_err"),
                _ => false,
            }),
        _ => false,
    }
}

/// Whether a statement logs at a level that speaks of a failure.
pub fn logs_failure(view: &View, statement: u32) -> bool {
    let node = match view.kind(statement) {
        "expression_statement" => view.children(statement).first().copied(),
        _ => Some(statement),
    };
    node.filter(|node| view.kind(*node) == "macro_invocation")
        .and_then(|node| view.field(node, "macro"))
        .and_then(|name| view.text(name).rsplit("::").next())
        .is_some_and(|name| FAILURE_LOGS.contains(&name))
}

/// Whether a statement keeps the failure where it is read later, as in `self.duplicates.push(name)`.
pub fn records_failure(view: &View, statement: u32) -> bool {
    let node = match view.kind(statement) {
        "expression_statement" => view.children(statement).first().copied(),
        _ => Some(statement),
    };
    let Some(call) = node.filter(|node| view.kind(*node) == "call_expression") else {
        return false;
    };
    let kept = receiver(view, call)
        .filter(|list| view.kind(*list) == "field_expression")
        .and_then(|list| view.field(list, "field"))
        .map(|field| view.text(field).to_lowercase());
    let failure =
        |word: &str| FAILURES.contains(&word) || word.strip_suffix('s').is_some_and(|one| FAILURES.contains(&one));
    callee(view, call).is_some_and(|name| KEEPING.contains(&name))
        && kept.is_some_and(|field| field.split('_').any(failure))
}

/// Whether the failure that led into `block` was logged before its statement `from`.
pub fn told(view: &View, block: u32, from: usize) -> bool {
    failure_block(view, block)
        && view
            .children(block)
            .iter()
            .take(from)
            .any(|earlier| logs_failure(view, *earlier))
}
