use super::Pass;
use super::searched::{List, Search};
use crate::rust::rules::methods;
use crate::rust::rules::support::{View, arguments, callee, calls, outer_function, receiver};

pub fn few(index: &methods::Index, search: &Search) -> bool {
    let List::Own(field) = &search.list else { return false };
    let owner = search.function.rsplit_once("::").map_or("", |(owner, _)| owner);
    index.field(owner, field).is_some_and(|kind| kind.trim_start_matches('&').starts_with('[') && kind.contains(';'))
}

fn written_out(view: &View, given: u32) -> bool {
    let inner = view.field(given, "value").filter(|_| view.kind(given) == "reference_expression");
    view.kind(inner.unwrap_or(given)) == "array_expression"
}

pub fn given_few(view: &View, pass: &Pass) -> bool {
    let place = |closure: &u32| {
        let given = view.field(*closure, "parameters").map(|list| view.children(list)).unwrap_or_default();
        given.iter().position(|one| view.text(*one).split(':').next().is_some_and(|name| name.trim() == pass.walked))
    };
    let mut around = std::iter::successors(view.parent(pass.body), |at| view.parent(*at));
    let Some((closure, at)) = around.find_map(|node| {
        let at = Some(node).filter(|node| view.kind(*node) == "closure_expression").as_ref().and_then(place)?;
        Some((node, at))
    }) else {
        return false;
    };
    let held = view.parent(closure).filter(|held| view.kind(*held) == "let_declaration");
    let name = held.and_then(|held| view.field(held, "pattern")).map(|name| view.text(name));
    let Some((name, function)) = name.zip(outer_function(view, closure)) else { return false };
    let calls: Vec<u32> = view
        .below(function)
        .filter(|node| {
            view.kind(*node) == "call_expression"
                && view.field(*node, "function").is_some_and(|on| view.text(on) == name)
        })
        .collect();
    !calls.is_empty()
        && calls.iter().all(|call| arguments(view, *call).get(at).is_some_and(|given| written_out(view, *given)))
}

pub fn after_a_lookup(view: &View, scan: u32) -> bool {
    let around = std::iter::successors(view.parent(scan), |at| view.parent(*at));
    let mut otherwise = around.filter(|node| {
        view.kind(*node) == "call_expression" && matches!(callee(view, *node), Some("or_else" | "unwrap_or_else"))
    });
    otherwise.any(|call| {
        let first = receiver(view, call).filter(|first| !view.below(*first).any(|node| node == scan));
        first.is_some_and(|first| calls(view, first).into_iter().any(|call| callee(view, call) == Some("get")))
    })
}
