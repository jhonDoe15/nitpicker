use crate::rust::rules::support::{View, arguments, callee, receiver};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fate {
    Passed,
    Dropped,
    Judged,
}

const DROPS: &[&str] = &[
    "ok",
    "is_ok",
    "is_err",
    "unwrap_or",
    "unwrap_or_default",
    "unwrap_or_else",
    "map_or",
    "map_or_else",
    "or_else",
];
const DUPLICATES: &[&str] = &[
    "unique",
    "duplicate",
    "conflict",
    "already",
    "exists",
    "23505",
    "1062",
    "409",
];
const REFUSALS: &[&str] = &[
    "INTERNAL_SERVER_ERROR",
    "BAD_REQUEST",
    "BAD_GATEWAY",
    "SERVICE_UNAVAILABLE",
    "InternalServerError",
    "BadRequest",
    "ServiceUnavailable",
    "BadGateway",
];
const ENDS: &[&str] = &["bail", "panic", "unreachable", "todo", "unimplemented"];

pub fn knows_duplicates(text: &str) -> bool {
    let text = text.to_ascii_lowercase();
    DUPLICATES.iter().any(|sign| text.contains(sign))
}

pub fn macro_name<'f>(view: &View<'f>, node: u32) -> &'f str {
    let name = view.field(node, "macro").map_or("", |name| view.text(name));
    name.rsplit("::").next().unwrap_or(name)
}

fn gives_failure(view: &View, branch: u32) -> bool {
    let text = view.text(branch);
    REFUSALS.iter().any(|status| text.contains(status))
        || view.below(branch).any(|node| match view.kind(node) {
            "return_expression" | "try_expression" => true,
            "macro_invocation" => ENDS.contains(&macro_name(view, node)),
            "call_expression" => {
                let name = callee(view, node).unwrap_or_default();
                name == "Err" || name == "exit" || name.ends_with("Error") || name == "into_response"
            }
            _ => false,
        })
}

fn of_branch(view: &View, branch: Option<u32>) -> Fate {
    if branch.is_some_and(|branch| gives_failure(view, branch)) {
        Fate::Passed
    } else {
        Fate::Dropped
    }
}

fn of_match(view: &View, matched: u32) -> Fate {
    let arms = view
        .field(matched, "body")
        .map(|body| view.children(body).to_vec())
        .unwrap_or_default();
    let mut found = Fate::Passed;
    for arm in arms {
        let Some(pattern) = view.field(arm, "pattern") else {
            continue;
        };
        let text = view.text(pattern);
        let is_own = text.starts_with("Ok(") || text.starts_with("Some(");
        if is_own {
            continue;
        }
        let is_plain = view.below(pattern).filter(|node| *node != pattern).all(|node| {
            matches!(
                view.kind(node),
                "identifier" | "tuple_struct_pattern" | "or_pattern" | "remaining_field_pattern"
            )
        });
        if !is_plain || knows_duplicates(text) {
            return Fate::Judged;
        }
        let value = view.field(arm, "value");
        if value.is_some_and(|value| knows_duplicates(view.text(value))) {
            return Fate::Judged;
        }
        let gives_name = value.is_some_and(|value| view.text(value) == text);
        if !gives_name && of_branch(view, value) == Fate::Dropped {
            found = Fate::Dropped;
        }
    }
    found
}

fn of_condition(view: &View, node: u32, is_failure: bool) -> Fate {
    let mut outer = std::iter::successors(Some(node), |at| view.parent(*at));
    let Some(branch) = outer.find(|at| matches!(view.kind(*at), "if_expression" | "while_expression")) else {
        return Fate::Passed;
    };
    let side = if is_failure { "consequence" } else { "alternative" };
    let taken = view.field(branch, side);
    if view
        .field(branch, "consequence")
        .is_some_and(|side| knows_duplicates(view.text(side)))
        && is_failure
    {
        return Fate::Judged;
    }
    of_branch(view, taken)
}

fn of_method(view: &View, call: u32) -> Option<Fate> {
    let name = callee(view, call).unwrap_or_default();
    match name {
        "is_err" => Some(of_condition(view, call, true)),
        "is_ok" => Some(of_condition(view, call, false)),
        "unwrap" | "expect" => Some(Fate::Passed),
        _ if DROPS.contains(&name) => Some(Fate::Dropped),
        _ if arguments(view, call)
            .iter()
            .any(|given| knows_duplicates(view.text(*given))) =>
        {
            Some(Fate::Judged)
        }
        _ => None,
    }
}

fn of_let(view: &View, holder: u32) -> Fate {
    let pattern = view.field(holder, "pattern").map_or("", |pattern| view.text(pattern));
    if pattern.is_empty() || pattern.starts_with('_') {
        return Fate::Dropped;
    }
    match view.field(holder, "alternative") {
        Some(other) => of_branch(view, Some(other)),
        None => Fate::Passed,
    }
}

pub fn is_tail(view: &View, node: u32) -> bool {
    let block = view.parent(node).filter(|outer| view.kind(*outer) == "block");
    block.is_some_and(|block| {
        let ends = view.kind(node) != "let_declaration" && !view.text(node).ends_with(';');
        ends && view.children(block).last() == Some(&node)
    })
}

pub fn fate(view: &View, node: u32) -> Fate {
    let mut at = node;
    while let Some(outer) = view.parent(at) {
        match view.kind(outer) {
            "try_expression" | "return_expression" => return Fate::Passed,
            "field_expression" => {
                let call = view.parent(outer).filter(|call| receiver(view, *call) == Some(at));
                let Some(call) = call else { return Fate::Passed };
                if let Some(found) = of_method(view, call) {
                    return found;
                }
                at = call;
                continue;
            }
            "let_declaration" => return of_let(view, outer),
            "let_condition" => {
                let pattern = view.field(outer, "pattern").map_or("", |pattern| view.text(pattern));
                return of_condition(view, outer, pattern.starts_with("Err"));
            }
            "match_expression" if view.field(outer, "value") == Some(at) => return of_match(view, outer),
            "expression_statement" if view.text(outer).ends_with(';') => return Fate::Dropped,
            "block" if !is_tail(view, at) => return Fate::Dropped,
            "function_item" | "closure_expression" | "arguments" | "async_block" => return Fate::Passed,
            _ => {}
        }
        at = outer;
    }
    Fate::Passed
}
