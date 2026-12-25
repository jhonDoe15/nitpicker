use crate::rust::rules::per_item::batch::around::order::plain;
use crate::rust::rules::per_item::batch::{Statement, sql, statement, within};
use crate::rust::rules::per_item::queries::library;
use crate::rust::rules::per_item::shape::pattern;
use crate::rust::rules::support::{View, bound, callee, calls, declaration, reads};

const LOOKS_UP: &[&str] = &["get", "get_mut", "contains_key", "contains", "remove", "insert", "find"];
const UNIQUE: &[&str] = &["id", "name", "uuid", "slug", "key"];
const LEAVES: &[&str] = &["continue_expression", "break_expression", "return_expression"];

fn looks_up(view: &View, node: u32) -> bool {
    calls(view, node)
        .into_iter()
        .any(|call| library(view, call).is_some() || callee(view, call).is_some_and(|name| LOOKS_UP.contains(&name)))
}

fn held_values(view: &View, around: u32, condition: u32) -> Vec<u32> {
    let names = view.below(condition).filter(|node| view.kind(*node) == "identifier");
    let held = names.filter_map(|name| declaration(view, name, view.text(name)));
    held.filter(|held| within(view, around, *held))
        .filter_map(|held| view.field(held, "value"))
        .collect()
}

fn finds_out(view: &View, around: u32, condition: u32) -> bool {
    looks_up(view, condition)
        || held_values(view, around, condition)
            .into_iter()
            .any(|value| looks_up(view, value))
}

fn asks_a_query(view: &View, around: u32, condition: u32) -> bool {
    let mut read = held_values(view, around, condition)
        .into_iter()
        .flat_map(|value| calls(view, value));
    read.any(|call| library(view, call).is_some())
}

fn leaves(view: &View, block: u32) -> bool {
    let Some(last) = view.children(block).last().copied() else {
        return false;
    };
    let inner = view
        .children(last)
        .first()
        .copied()
        .filter(|_| view.kind(last) == "expression_statement");
    LEAVES.contains(&view.kind(inner.unwrap_or(last)))
}

fn after_a_hit(view: &View, around: u32, call: u32) -> bool {
    view.below(around)
        .filter(|node| view.kind(*node) == "if_expression" && !within(view, *node, call))
        .any(|node| {
            let hit = view
                .field(node, "condition")
                .filter(|at| view.kind(*at) == "let_condition");
            let skips = view.field(node, "consequence").is_some_and(|block| leaves(view, block));
            skips
                && view.nodes[node as usize].end <= view.nodes[call as usize].start
                && hit.is_some_and(|hit| looks_up(view, hit))
        })
}

fn names_one(view: &View, items: &[String], condition: u32, how: &str) -> bool {
    if view.kind(condition) != "binary_expression" || view.marks(condition) != how {
        return false;
    }
    let reads_item = |side: u32| items.iter().any(|item| reads(view, side, item));
    let unique = |side: u32| {
        let field = view.field(side, "field").map_or("", |field| view.text(field));
        UNIQUE.contains(&field) && reads_item(side)
    };
    match view.children(condition) {
        [left, right] => unique(*left) && !reads_item(*right) || unique(*right) && !reads_item(*left),
        _ => false,
    }
}

pub fn picks_one(view: &View, around: u32, call: u32) -> bool {
    let items = pattern(view, around)
        .map(|pattern| bound(view, pattern))
        .unwrap_or_default();
    view.below(around)
        .filter(|node| view.kind(*node) == "if_expression")
        .any(|node| {
            let (Some(condition), Some(body)) = (view.field(node, "condition"), view.field(node, "consequence")) else {
                return false;
            };
            let guards = within(view, body, call) && names_one(view, &items, condition, "==");
            let skips = view.nodes[node as usize].end <= view.nodes[call as usize].start && leaves(view, body);
            guards || skips && names_one(view, &items, condition, "!=")
        })
}

pub fn on_a_path_that_leaves(view: &View, around: u32, call: u32) -> bool {
    let mut at = view.parent(call);
    while let Some(outer) = at.filter(|outer| *outer != around) {
        let holder = view.parent(outer).map_or("", |holder| view.kind(holder));
        let branch = matches!(holder, "if_expression" | "match_arm");
        if branch && view.kind(outer) == "block" && leaves(view, outer) {
            return true;
        }
        at = view.parent(outer);
    }
    false
}

fn matched(view: &View, arm: u32) -> Option<u32> {
    view.parent(view.parent(arm)?)
}

fn missed(view: &View, around: u32, outer: u32, at: u32) -> bool {
    match view.kind(outer) {
        "match_arm" => {
            let none = view
                .field(outer, "pattern")
                .is_some_and(|pattern| matches!(view.text(pattern), "None" | "_"));
            let on = matched(view, outer).and_then(|found| view.field(found, "value"));
            none && on.is_some_and(|on| finds_out(view, around, on))
        }
        "if_expression" => {
            let Some(condition) = view.field(outer, "condition") else {
                return false;
            };
            let otherwise = view
                .field(outer, "alternative")
                .is_some_and(|other| within(view, other, at));
            let absent = view.text(condition).starts_with('!')
                || ["is_none()", "== None"]
                    .iter()
                    .any(|form| view.text(condition).contains(form));
            let missing = (otherwise || absent) && finds_out(view, around, condition);
            !within(view, condition, at) && (missing || asks_a_query(view, around, condition))
        }
        "let_declaration" => {
            let otherwise = view
                .field(outer, "alternative")
                .is_some_and(|other| within(view, other, at));
            otherwise
                && view
                    .field(outer, "value")
                    .is_some_and(|value| finds_out(view, around, value))
        }
        _ => false,
    }
}

pub fn on_a_miss(view: &View, around: u32, call: u32) -> bool {
    if after_a_hit(view, around, call) {
        return true;
    }
    let mut at = call;
    while let Some(outer) = view.parent(at).filter(|outer| *outer != around) {
        if missed(view, around, outer, at) {
            return true;
        }
        at = outer;
    }
    false
}

fn elsewhere(view: &View, call: u32, other: u32) -> bool {
    let (own, other) = (plain(view, call), plain(view, other));
    own.zip(other)
        .is_some_and(|(own, other)| sql::table(&own) != sql::table(&other))
}

fn different(view: &View, branch: u32, call: u32, own: Option<Statement>) -> bool {
    let mut queries = calls(view, branch)
        .into_iter()
        .filter_map(|call| Some((call, library(view, call)?)))
        .peekable();
    if queries.peek().is_none() {
        return view.below(branch).any(|node| view.kind(node) == "await_expression");
    }
    own.is_none()
        || queries.any(|(other, library)| statement(view, other, library) != own || elsewhere(view, call, other))
}

fn siblings(view: &View, outer: u32, at: u32) -> Vec<u32> {
    match view.kind(outer) {
        "match_arm" => {
            let arms = view
                .parent(outer)
                .map(|block| view.children(block).to_vec())
                .unwrap_or_default();
            arms.into_iter().filter(|arm| *arm != outer).collect()
        }
        "if_expression" if view.field(outer, "condition") != Some(at) => {
            let branches = [view.field(outer, "consequence"), view.field(outer, "alternative")];
            branches.into_iter().flatten().filter(|branch| *branch != at).collect()
        }
        _ => Vec::new(),
    }
}

pub fn one_of_several_actions(view: &View, around: u32, call: u32, own: Option<Statement>) -> bool {
    let mut at = call;
    while let Some(outer) = view.parent(at).filter(|outer| *outer != around) {
        if siblings(view, outer, at)
            .into_iter()
            .any(|branch| different(view, branch, call, own))
        {
            return true;
        }
        at = outer;
    }
    false
}

fn gives_up_on_the_item(view: &View, node: u32) -> bool {
    let Some(condition) = view.field(node, "condition") else {
        return false;
    };
    let failed = view
        .field(condition, "pattern")
        .is_some_and(|pattern| view.text(pattern).starts_with("Err("));
    let waits = || {
        view.below(condition)
            .any(|inner| view.kind(inner) == "await_expression")
    };
    let skips = || {
        let branch = view.field(node, "consequence");
        branch.is_some_and(|branch| {
            view.below(branch)
                .any(|inner| view.kind(inner) == "continue_expression")
        })
    };
    failed && waits() && skips()
}

pub fn after_a_failure_that_skips(view: &View, around: u32, call: u32) -> bool {
    let start = view.nodes[call as usize].start;
    let mut before = view.below(around).filter(|node| view.kind(*node) == "if_expression");
    before.any(|node| view.nodes[node as usize].end <= start && gives_up_on_the_item(view, node))
}

pub fn in_a_scope_of_its_own(view: &View, around: u32, call: u32) -> bool {
    let mut at = view.parent(call);
    while let Some(outer) = at.filter(|outer| *outer != around) {
        if view.kind(outer) == "closure_expression" {
            return true;
        }
        at = view.parent(outer);
    }
    false
}

pub fn changes_the_schema(view: &View, around: u32) -> bool {
    calls(view, around)
        .into_iter()
        .any(|call| callee(view, call) == Some("batch_execute"))
}

pub fn shows_progress(view: &View, around: u32) -> bool {
    view.below(around)
        .filter(|node| view.kind(*node) == "macro_invocation")
        .any(|node| {
            let name = view.field(node, "macro").map_or("", |name| view.text(name));
            matches!(name, "println" | "print" | "eprintln" | "eprint")
        })
}
