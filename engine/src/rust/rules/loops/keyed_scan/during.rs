use super::few::given_few;
use super::{Pass, fixed};
use crate::rust::rules::per_item::shape::{self, per_element};
use crate::rust::rules::support::{View, bound_within, reads, receiver};

fn root(view: &View, node: u32, moved: &[&str]) -> Option<u32> {
    let mut at = node;
    loop {
        if moved.contains(&view.text(at)) {
            return None;
        }
        let inner = match view.kind(at) {
            "field_expression" => view.field(at, "value"),
            "call_expression" => receiver(view, at),
            "reference_expression" => view.field(at, "value"),
            "parenthesized_expression" | "try_expression" | "await_expression" => view.children(at).first().copied(),
            _ => None,
        };
        match inner {
            Some(inner) => at = inner,
            None => return Some(at),
        }
    }
}

pub fn kept(view: &View, pass: &Pass, moved: &[&str], node: u32) -> bool {
    let Some(root) = root(view, node, moved) else {
        return false;
    };
    let same = match view.kind(root) {
        "self" => true,
        "identifier" => !fixed(view, root) && !bound_within(view, pass.body, root, view.text(root)),
        _ => false,
    };
    same && !pass.element.iter().any(|name| reads(view, node, name))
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
