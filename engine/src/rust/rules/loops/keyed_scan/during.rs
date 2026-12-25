use super::few::given_few;
use super::{Pass, fixed};
use crate::rust::rules::per_item::shape::{self, per_element};
use crate::rust::rules::support::{View, bound_within, callee, calls, reads, receiver};

const CHANGES: &[&str] = &[
    "push",
    "insert",
    "extend",
    "append",
    "remove",
    "swap",
    "swap_remove",
    "pop",
    "retain",
    "clear",
    "truncate",
    "drain",
    "sort",
    "sort_by",
    "sort_by_key",
    "reverse",
];
const ADDS: &[&str] = &["push", "extend", "append"];
pub fn moves(name: &str) -> bool {
    CHANGES.contains(&name) && !ADDS.contains(&name)
}

fn root(view: &View, node: u32) -> u32 {
    let mut at = node;
    loop {
        let inner = match view.kind(at) {
            "field_expression" => view.field(at, "value"),
            "call_expression" => receiver(view, at),
            "reference_expression" => view.field(at, "value"),
            "parenthesized_expression" | "try_expression" | "await_expression" => view.children(at).first().copied(),
            _ => None,
        };
        match inner {
            Some(inner) => at = inner,
            None => return at,
        }
    }
}

pub fn kept(view: &View, pass: &Pass, node: u32) -> bool {
    let root = root(view, node);
    let same = match view.kind(root) {
        "self" => true,
        "identifier" => !fixed(view, root) && !bound_within(view, pass.body, root, view.text(root)),
        _ => false,
    };
    same && !pass.element.iter().any(|name| reads(view, node, name))
}

pub fn last_name(text: &str) -> &str {
    text.rsplit('.').next().unwrap_or(text).trim()
}

pub fn changed(view: &View, pass: &Pass) -> Vec<String> {
    let changes = calls(view, pass.body).into_iter();
    let changes = changes.filter(|call| callee(view, *call).is_some_and(|name| CHANGES.contains(&name)));
    let assigned = view
        .below(pass.body)
        .filter(|node| view.kind(*node) == "assignment_expression");
    let assigned = assigned.filter_map(|node| view.field(node, "left"));
    let assigned = assigned.filter_map(|left| match view.kind(left) {
        "index_expression" => view.children(left).first().copied(),
        _ => Some(left),
    });
    let changed = changes.filter_map(|call| receiver(view, call)).chain(assigned);
    changed.map(|on| last_name(view.text(on)).to_string()).collect()
}

pub fn walks_many(view: &View, pass: &Pass) -> bool {
    let Some(around) = view.parent(pass.body).filter(|_| !pass.fixed && !given_few(view, pass)) else {
        return false;
    };
    if view.kind(around) == "for_expression" {
        return view
            .field(around, "value")
            .is_some_and(|over| !shape::fixed(view, over));
    }
    let call = view.parent(around).and_then(|list| view.parent(list));
    call.is_some_and(|call| per_element(view, call, around))
}
