use crate::rust::rules::methods::called;
use crate::rust::rules::per_item::queries::library;
use crate::rust::rules::per_item::shape::pattern;
use crate::rust::rules::support::{View, arguments, bound, callee, calls, reads, receiver};

const BUILDS: &[&str] = &[
    "default",
    "new",
    "into",
    "from",
    "msg",
    "anyhow",
    "to_string",
    "to_owned",
    "clone",
    "format",
    "with_capacity",
];
const FALLBACKS: &[&str] = &["or_else", "unwrap_or_else", "map_or_else"];
const STOPS: &[&str] = &[
    "any",
    "all",
    "find",
    "find_map",
    "position",
    "next",
    "take_while",
    "map_while",
    "take",
];

fn in_an_error(view: &View, call: u32, branch: u32) -> bool {
    let mut at = call;
    while let Some(outer) = view.parent(at).filter(|_| at != branch) {
        if callee(view, outer) == Some("Err") {
            return true;
        }
        at = outer;
    }
    false
}

fn asks(view: &View, branch: u32) -> bool {
    calls(view, branch).into_iter().any(|call| {
        let name = callee(view, call).unwrap_or_default();
        !name.starts_with(char::is_uppercase) && !BUILDS.contains(&name) && !in_an_error(view, call, branch)
    })
}

fn result_of(view: &View, function: u32, call: u32) -> Option<String> {
    let start = view.nodes[call as usize].start;
    let holds = |node: &u32| {
        let value = view.field(*node, "value");
        view.kind(*node) == "let_declaration"
            && value.is_some_and(|value| view.nodes[value as usize].start <= start && view.below(value).contains(&call))
    };
    let held = view.below(function).find(holds)?;
    let pattern = view.field(held, "pattern")?;
    bound(view, pattern).pop()
}

fn about(view: &View, node: u32, call: u32, result: Option<&String>) -> bool {
    view.below(node).contains(&call) || result.is_some_and(|name| reads(view, node, name))
}

fn miss_branches(view: &View, node: u32, call: u32, result: Option<&String>) -> Vec<u32> {
    let is_about = |part: Option<u32>| part.is_some_and(|part| about(view, part, call, result));
    match view.kind(node) {
        "match_arm" => {
            let found = view.parent(node).and_then(|block| view.parent(block));
            let none = view
                .field(node, "pattern")
                .is_some_and(|pattern| matches!(view.text(pattern), "None" | "_"));
            let missed = none && is_about(found.and_then(|found| view.field(found, "value")));
            view.field(node, "value").filter(|_| missed).into_iter().collect()
        }
        "if_expression" => {
            let Some(condition) = view.field(node, "condition").filter(|at| is_about(Some(*at))) else {
                return Vec::new();
            };
            let absent = view.text(condition).contains("is_none()") || view.text(condition).starts_with('!');
            let branch = if absent { "consequence" } else { "alternative" };
            view.field(node, branch).into_iter().collect()
        }
        "let_declaration" if is_about(view.field(node, "value")) => {
            view.field(node, "alternative").into_iter().collect()
        }
        "call_expression" if callee(view, node).is_some_and(|name| FALLBACKS.contains(&name)) => {
            let on = receiver(view, node);
            arguments(view, node).into_iter().filter(|_| is_about(on)).collect()
        }
        _ => Vec::new(),
    }
}

pub fn asks_elsewhere(view: &View, function: u32, call: u32) -> bool {
    let result = result_of(view, function, call);
    view.below(function)
        .flat_map(|node| miss_branches(view, node, call, result.as_ref()))
        .any(|branch| asks(view, branch))
}

pub fn stops_early(view: &View, around: u32) -> bool {
    if view.kind(around) != "closure_expression" {
        return false;
    }
    let mut at = view.parent(around).and_then(|list| view.parent(list));
    while let Some(call) = at {
        if callee(view, call).is_some_and(|name| STOPS.contains(&name)) {
            return true;
        }
        let field = view
            .parent(call)
            .filter(|field| view.field(*field, "value") == Some(call));
        at = field
            .and_then(|field| view.parent(field))
            .filter(|next| view.kind(*next) == "call_expression");
    }
    false
}

fn item_names(view: &View, around: u32) -> Vec<String> {
    pattern(view, around)
        .map(|pattern| bound(view, pattern))
        .unwrap_or_default()
}

fn reads_outside(view: &View, node: u32, except: u32, item: &str) -> bool {
    let inside = view.below(except).collect::<Vec<_>>();
    let mut others = view.below(node).filter(|inner| !inside.contains(inner));
    others.any(|inner| view.kind(inner) == "identifier" && view.text(inner) == item)
}

fn holds_both(view: &View, around: u32, used: u32, items: &[String]) -> bool {
    let mut at = used;
    while let Some(outer) = view.parent(at).filter(|outer| *outer != around) {
        match view.kind(outer) {
            "arguments" | "tuple_expression" | "field_initializer_list" | "assignment_expression" => {
                if items.iter().any(|item| reads_outside(view, outer, used, item)) {
                    return true;
                }
                at = outer;
            }
            "macro_invocation" | "block" => return false,
            _ => at = outer,
        }
    }
    false
}

fn new_ids(view: &View, around: u32, call: u32) -> Vec<u32> {
    let Some(id) = result_of(view, around, call) else {
        return vec![call];
    };
    let mut names = vec![id];
    let lets = view.below(around).filter(|node| view.kind(*node) == "let_declaration");
    for held in lets {
        let Some(value) = view.field(held, "value") else {
            continue;
        };
        let taken = [".get", ".try_get", ".id"]
            .iter()
            .any(|part| view.text(value).contains(part));
        if taken && names.iter().any(|name| reads(view, value, name)) {
            names.extend(
                view.field(held, "pattern")
                    .and_then(|pattern| bound(view, pattern).pop()),
            );
        }
    }
    let named = |node: &u32| view.kind(*node) == "identifier" && names.iter().any(|name| name == view.text(*node));
    view.below(around).filter(named).collect()
}

fn reads_the_last_id(view: &View, around: u32) -> bool {
    view.below(around)
        .any(|node| view.kind(node) == "field_identifier" && view.text(node) == "last_insert_id")
        && calls(view, around)
            .into_iter()
            .all(|call| callee(view, call) != Some("last_insert_id"))
}

pub fn keeps_new_id(view: &View, around: u32, call: u32) -> bool {
    if reads_the_last_id(view, around) {
        return true;
    }
    let items = item_names(view, around);
    new_ids(view, around, call)
        .into_iter()
        .any(|used| holds_both(view, around, used, &items))
}

fn given_to(view: &View, around: u32, used: u32) -> Option<u32> {
    let mut at = used;
    while let Some(outer) = view.parent(at).filter(|outer| *outer != around) {
        match view.kind(outer) {
            "arguments" | "macro_invocation" => {
                return (view.kind(outer) == "macro_invocation")
                    .then_some(outer)
                    .or_else(|| view.parent(outer));
            }
            "block" => return None,
            _ => at = outer,
        }
    }
    None
}

pub fn binds_new_id(view: &View, around: u32, call: u32) -> bool {
    new_ids(view, around, call)
        .into_iter()
        .filter_map(|used| given_to(view, around, used))
        .any(|taken| {
            let checked = view.kind(taken) == "macro_invocation" && view.text(taken).contains("query");
            checked || matches!(callee(view, taken), Some("bind" | "eq" | "values")) || library(view, taken).is_some()
        })
}

pub fn new_id_given_to(view: &View, around: u32, call: u32) -> Vec<String> {
    let taken = new_ids(view, around, call)
        .into_iter()
        .filter_map(|used| given_to(view, around, used));
    taken.filter_map(|taken| called(view, taken)).collect()
}
