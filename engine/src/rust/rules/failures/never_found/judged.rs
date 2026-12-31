use super::Name;
use crate::rust::rules::crates::resolved;
use crate::rust::rules::support::{View, bound};

const ROW_NOT_FOUND: &str = "sqlx::Error::RowNotFound";

pub fn path_of(view: &View, node: u32, written: &str) -> String {
    resolved(view, node).unwrap_or_else(|| written.trim_start_matches("::").to_string())
}

pub fn names_it(view: &View, node: u32) -> bool {
    view.below(node).any(|inner| {
        let written = view.text(inner);
        written.ends_with("RowNotFound") && path_of(view, inner, written) == ROW_NOT_FOUND
    })
}

/// Whether the node reads the name that stands for the error, not one that `body` binds again.
fn is_value(view: &View, node: u32, name: &str, body: u32) -> bool {
    let bindings = view.bindings();
    view.text(node).trim_start_matches(['&', '*']) == name
        && view.below(node).all(|inner| {
            bindings
                .resolve(inner)
                .is_none_or(|binding| !view.below(body).contains(&binding.node))
        })
}

pub fn judges(view: &View, body: u32, name: &str) -> bool {
    view.below(body).any(|node| match view.kind(node) {
        "match_expression" => {
            let on_it = view
                .field(node, "value")
                .is_some_and(|value| is_value(view, value, name, body));
            on_it && arms(view, node).into_iter().any(|(pattern, _)| names_it(view, pattern))
        }
        "let_condition" => {
            let on_it = view
                .field(node, "value")
                .is_some_and(|value| is_value(view, value, name, body));
            on_it
                && view
                    .field(node, "pattern")
                    .is_some_and(|pattern| names_it(view, pattern))
        }
        "binary_expression" => {
            let sides = [view.field(node, "left"), view.field(node, "right")];
            let has_name = sides.iter().flatten().any(|side| is_value(view, *side, name, body));
            matches!(view.marks(node), "==" | "!=") && has_name && names_it(view, node)
        }
        "macro_invocation" => {
            let is_matches = view
                .field(node, "macro")
                .is_some_and(|called| view.text(called) == "matches");
            let written = view.text(node).split_once('(').map_or("", |(_, inside)| inside);
            let first = written.split(',').next().unwrap_or_default().trim();
            is_matches && first.trim_start_matches(['&', '*']) == name && names_it(view, node)
        }
        _ => false,
    })
}

pub fn arms(view: &View, matched: u32) -> Vec<(u32, u32)> {
    let Some(body) = view.field(matched, "body") else {
        return Vec::new();
    };
    view.children(body)
        .iter()
        .filter_map(|arm| Some((view.field(*arm, "pattern")?, view.field(*arm, "value")?)))
        .collect()
}

pub fn owner(view: &View, node: u32) -> Option<String> {
    let mut at = view.parent(node);
    while let Some(inner) = at {
        if view.kind(inner) == "impl_item" {
            let written = view.text(view.field(inner, "type")?);
            return Some(written.split('<').next().unwrap_or(written).to_string());
        }
        at = view.parent(inner);
    }
    None
}

fn function(view: &View, node: u32) -> Option<(Name, Vec<usize>)> {
    let name = view.text(view.field(node, "name")?).to_string();
    let body = view.field(node, "body")?;
    let parameters: Vec<u32> = view
        .children(view.field(node, "parameters")?)
        .iter()
        .copied()
        .filter(|one| view.kind(*one) == "parameter")
        .collect();
    let judged = parameters
        .iter()
        .enumerate()
        .filter(|(_, one)| {
            let pattern = view.field(**one, "pattern");
            let names = pattern.map_or_default(|pattern| bound(view, pattern));
            names.iter().any(|name| judges(view, body, name))
        })
        .map(|(at, _)| at)
        .collect();
    let count = parameters.len();
    let owner = owner(view, node);
    Some((Name { owner, name, count }, judged))
}

pub fn functions(view: &View) -> Vec<(Name, Vec<usize>)> {
    view.all()
        .filter(|node| view.kind(*node) == "function_item")
        .filter_map(|node| function(view, node))
        .collect()
}
