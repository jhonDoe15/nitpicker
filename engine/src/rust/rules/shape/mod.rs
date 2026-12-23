//! Rules on the shape of an item that could be written more simply.
pub mod derive;
#[cfg(test)]
mod tests;

use crate::rust::rules::support::{View, attributes};

/// The paths of the attributes written before an item: `inline`, `derive`, `tokio::main`.
pub(super) fn attribute_paths(view: &View, item: u32) -> Vec<String> {
    let path = |text: &str| {
        let inner = text
            .trim_start_matches('#')
            .trim_start_matches('[')
            .trim_end_matches(']');
        inner
            .split(['(', '='])
            .next()
            .unwrap_or_default()
            .split_whitespace()
            .collect()
    };
    attributes(view, item).into_iter().map(path).collect()
}

/// Whether every attribute of an item is one of `allowed`.
pub(super) fn only_attributes(view: &View, item: u32, allowed: &[&str]) -> bool {
    attribute_paths(view, item)
        .iter()
        .all(|path| allowed.contains(&path.as_str()))
}

/// The first child of a node with the kind.
pub(super) fn child_of_kind(view: &View, node: u32, kind: &str) -> Option<u32> {
    view.children(node)
        .iter()
        .copied()
        .find(|child| view.kind(*child) == kind)
}
