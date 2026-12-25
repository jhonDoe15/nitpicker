use crate::rust::rules::support::{View, bound, reads};

const EXITS: &[&str] = &["return_expression", "break_expression"];

fn covers(view: &View, outer: u32, inner: u32) -> bool {
    let (outer, inner) = (&view.nodes[outer as usize], &view.nodes[inner as usize]);
    outer.start <= inner.start && inner.end <= outer.end
}

fn leaves(view: &View, statement: u32) -> bool {
    let inner = match view.kind(statement) {
        "expression_statement" => view.children(statement).first().copied(),
        _ => Some(statement),
    };
    inner.is_some_and(|inner| EXITS.contains(&view.kind(inner)))
}

fn followed_by_exit(view: &View, around: u32, call: u32) -> bool {
    let mut at = call;
    while at != around {
        if EXITS.contains(&view.kind(at)) {
            return true;
        }
        let Some(outer) = view.parent(at) else { break };
        let siblings = view.children(outer);
        let after = siblings.iter().skip_while(|sibling| **sibling != at).skip(1);
        if view.kind(outer) == "block" && after.clone().any(|sibling| leaves(view, *sibling)) {
            return true;
        }
        at = outer;
    }
    false
}

fn statement(view: &View, around: u32, call: u32) -> Option<u32> {
    let mut at = call;
    while at != around {
        if view.kind(at) == "let_declaration" {
            return Some(at);
        }
        at = view.parent(at)?;
    }
    None
}

fn good(pattern: &str) -> bool {
    pattern.starts_with("Ok(") || pattern.starts_with("Some(")
}

fn tests_success(view: &View, outer: u32, depends: &dyn Fn(u32) -> bool) -> bool {
    match view.kind(outer) {
        "if_expression" => view.field(outer, "condition").is_some_and(|condition| {
            let text = view.text(condition);
            let asks = text.contains("is_ok") || text.contains("is_some");
            let binds = view.kind(condition) == "let_condition"
                && view
                    .field(condition, "pattern")
                    .is_some_and(|pattern| good(view.text(pattern)));
            (asks || binds) && depends(condition)
        }),
        "match_arm" => {
            view.field(outer, "pattern")
                .is_some_and(|pattern| good(view.text(pattern)))
                && view
                    .parent(outer)
                    .and_then(|block| view.parent(block))
                    .is_some_and(|matched| view.field(matched, "value").is_some_and(depends))
        }
        _ => false,
    }
}

pub fn runs_once(view: &View, around: u32, call: u32) -> bool {
    if followed_by_exit(view, around, call) {
        return true;
    }
    let held = statement(view, around, call);
    let names = held
        .and_then(|held| view.field(held, "pattern"))
        .map(|pattern| bound(view, pattern));
    let names = names.unwrap_or_default();
    let depends = |node: u32| covers(view, node, call) || names.iter().any(|name| reads(view, node, name));
    let fallback = held.is_some_and(|held| {
        view.field(held, "alternative").is_some()
            && view
                .field(held, "pattern")
                .is_some_and(|pattern| good(view.text(pattern)))
    });
    view.below(around)
        .filter(|node| EXITS.contains(&view.kind(*node)))
        .any(|exit| {
            if fallback && held.is_some_and(|held| !covers(view, held, exit)) {
                return true;
            }
            let mut at = view.parent(exit);
            while let Some(outer) = at.filter(|outer| *outer != around) {
                if tests_success(view, outer, &depends) {
                    return true;
                }
                at = view.parent(outer);
            }
            false
        })
}

fn jumps(view: &View, statement: u32) -> Option<&'static str> {
    let inner = view
        .children(statement)
        .first()
        .copied()
        .filter(|_| view.kind(statement) == "expression_statement");
    let kind = view.kind(inner.unwrap_or(statement));
    ["return_expression", "break_expression"]
        .into_iter()
        .find(|jump| kind == *jump)
}

pub fn jump_after(view: &View, at: u32) -> Option<&'static str> {
    let parent = view.parent(at)?;
    if view.kind(parent) == "return_expression" {
        return Some("return_expression");
    }
    if view.kind(parent) != "block" {
        return None;
    }
    let later = view.children(parent).iter().skip_while(|statement| **statement != at);
    later.filter_map(|statement| jumps(view, *statement)).next()
}
