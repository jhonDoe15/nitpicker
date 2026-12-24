use crate::rust::rules::support::{View, arguments, bound, callee, calls, reads, receiver};

const BUILDS: &[&str] =
    &["default", "new", "into", "from", "msg", "anyhow", "to_string", "to_owned", "clone", "format", "with_capacity"];
const FALLBACKS: &[&str] = &["or_else", "unwrap_or_else", "map_or_else", "ok_or_else"];
const STOPS: &[&str] = &["any", "all", "find", "find_map", "position", "next", "take_while", "map_while", "take"];

fn asks(view: &View, branch: u32) -> bool {
    calls(view, branch).into_iter().any(|call| {
        let name = callee(view, call).unwrap_or_default();
        !name.starts_with(char::is_uppercase) && !BUILDS.contains(&name)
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
            let none = view.field(node, "pattern").is_some_and(|pattern| matches!(view.text(pattern), "None" | "_"));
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
        let field = view.parent(call).filter(|field| view.field(*field, "value") == Some(call));
        at = field.and_then(|field| view.parent(field)).filter(|next| view.kind(*next) == "call_expression");
    }
    false
}

fn item_names(view: &View, around: u32) -> Vec<String> {
    let pattern = view.field(around, "pattern").or_else(|| view.field(around, "parameters"));
    pattern.map(|pattern| bound(view, pattern)).unwrap_or_default()
}

fn holds_both(view: &View, around: u32, used: u32, items: &[String]) -> bool {
    let mut at = used;
    while let Some(outer) = view.parent(at).filter(|outer| *outer != around) {
        match view.kind(outer) {
            "arguments" | "tuple_expression" | "field_initializer_list" | "assignment_expression" => {
                return items.iter().any(|item| reads(view, outer, item));
            }
            "macro_invocation" | "block" => return false,
            _ => at = outer,
        }
    }
    false
}

pub fn keeps_new_id(view: &View, around: u32, call: u32) -> bool {
    let items = item_names(view, around);
    let Some(id) = result_of(view, around, call) else { return false };
    view.below(around)
        .filter(|node| view.kind(*node) == "identifier" && view.text(*node) == id)
        .any(|used| holds_both(view, around, used, &items))
}
