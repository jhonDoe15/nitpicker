use crate::rust::rules::per_item::batch::{Statement, statement};
use crate::rust::rules::per_item::queries::{behind_locals, library};
use crate::rust::rules::support::{View, arguments, callee, calls, outer_function, receiver};

fn names_self(view: &View, node: u32) -> bool {
    view.below(node).any(|inner| view.kind(inner) == "self")
}

fn binds_self(view: &View, call: u32) -> bool {
    let links = receiver(view, call)
        .map(|on| behind_locals(view, on))
        .unwrap_or_default();
    links.into_iter().any(|link| match view.kind(link) {
        "macro_invocation" => names_self(view, link),
        _ => callee(view, link) == Some("bind") && arguments(view, link).iter().any(|given| names_self(view, *given)),
    })
}

fn consumed(view: &View, function: u32) -> bool {
    let list = view.field(function, "parameters");
    list.and_then(|list| view.children(list).first())
        .is_some_and(|first| view.kind(*first) == "self_parameter" && !view.text(*first).contains('&'))
}

pub fn saves_itself(view: &View, node: u32) -> bool {
    let Some(function) = outer_function(view, node) else {
        return false;
    };
    let mut inserts = calls(view, function).into_iter().filter(|call| {
        library(view, *call).is_some_and(|found| statement(view, *call, found) == Some(Statement::Insert))
    });
    inserts.any(|call| consumed(view, function) || binds_self(view, call))
}
