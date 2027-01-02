use crate::rust::rules::per_item::shape::within;
use crate::rust::rules::support::{View, bound, reads};
use std::collections::HashMap;

const EXITS: &[&str] = &["return_expression", "break_expression"];

fn followed_by_exit(view: &View, around: u32, call: u32) -> bool {
    let mut at = call;
    while at != around {
        if EXITS.contains(&view.kind(at)) {
            return true;
        }
        let Some(outer) = view.parent(at) else { break };
        if first_jump(view, outer, at + 1).is_some() {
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
    let depends = |node: u32| within(view, node, call) || names.iter().any(|name| reads(view, node, name));
    let fallback = held.is_some_and(|held| {
        view.field(held, "alternative").is_some()
            && view
                .field(held, "pattern")
                .is_some_and(|pattern| good(view.text(pattern)))
    });
    view.below(around)
        .filter(|node| EXITS.contains(&view.kind(*node)))
        .any(|exit| {
            if fallback && held.is_some_and(|held| !within(view, held, exit)) {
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

/// The jump a statement is, if it returns or breaks.
pub fn jumps(view: &View, statement: u32) -> Option<&'static str> {
    let inner = view
        .children(statement)
        .first()
        .copied()
        .filter(|_| view.kind(statement) == "expression_statement");
    let kind = view.kind(inner.unwrap_or(statement));
    EXITS.iter().copied().find(|jump| kind == *jump)
}

fn jumps_by_block(view: &View) -> HashMap<u32, Vec<(u32, &'static str)>> {
    let mut found: HashMap<u32, Vec<(u32, &'static str)>> = HashMap::new();
    for (block, node) in (0..).zip(&view.nodes).filter(|(_, node)| node.kind == "block") {
        let leaving: Vec<_> = node
            .children
            .iter()
            .filter_map(|statement| Some((*statement, jumps(view, *statement)?)))
            .collect();
        if !leaving.is_empty() {
            found.insert(block, leaving);
        }
    }
    found
}

/// The first statement of the block, from the node `from` on, that returns or breaks.
fn first_jump(view: &View, block: u32, from: u32) -> Option<&'static str> {
    let leaving = view.jumps.get_or_init(|| jumps_by_block(view)).get(&block)?;
    let next = leaving.partition_point(|(statement, _)| *statement < from);
    leaving.get(next).map(|(_, jump)| *jump)
}

pub fn jump_after(view: &View, at: u32) -> Option<&'static str> {
    let parent = view.parent(at)?;
    if view.kind(parent) == "return_expression" {
        return Some("return_expression");
    }
    first_jump(view, parent, at)
}
