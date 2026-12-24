use crate::near::tree::{Node, contains};

const BARRIERS: &[&str] = &["assign", "update", "lambda", "function", "await", "yield"];
const CALLS: &[&str] = &["call", "optional-call", "new"];

#[derive(Clone, Copy, Default)]
pub struct Place {
    conditional: bool,
    after_call: bool,
}

fn any(node: &std::sync::Arc<Node>, kinds: &[&str]) -> bool {
    kinds.contains(&&*node.kind) || contains(node, &|inner| kinds.contains(&&*inner.kind), &|_| false)
}

pub fn replaceable(expression: &std::sync::Arc<Node>) -> bool {
    !any(expression, BARRIERS)
}

fn skipped(node: &Node, child: usize) -> bool {
    match &*node.kind {
        "conditional" | "optional-call" | "optional-index" => child > 0,
        "binary" => child > 0 && matches!(node.value.as_deref(), Some("&&" | "||" | "??")),
        _ => false,
    }
}

fn walk(node: &Node, names: &[String], conditional: bool, called: &mut bool, places: &mut [Place]) {
    let hole = node.value.as_deref().filter(|_| node.is_bound());
    if let Some(at) = hole.and_then(|name| names.iter().position(|parameter| parameter == name)) {
        places[at].conditional |= conditional;
        places[at].after_call |= *called;
    }
    for (at, child) in node.children.iter().enumerate() {
        walk(child, names, conditional || skipped(node, at), called, places);
    }
    *called |= CALLS.contains(&&*node.kind);
}

pub fn places(expression: &Node, names: &[String]) -> Vec<Place> {
    let mut places = vec![Place::default(); names.len()];
    walk(expression, names, false, &mut false, &mut places);
    places
}

pub fn movable(argument: &std::sync::Arc<Node>, place: Place) -> bool {
    if ["name", "literal", "this"].contains(&&*argument.kind) {
        return true;
    }
    let effects = any(argument, BARRIERS) || any(argument, CALLS);
    !effects && !place.conditional && !place.after_call
}
