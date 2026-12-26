use super::Pass;
use super::searched::{List, Search};
use crate::rust::bindings::base;
use crate::rust::rules::methods;
use crate::rust::rules::support::{View, arguments, callee, calls, outer_function, reads, receiver};

const LOOKUPS: &[&str] = &["get", "get_mut", "get_key_value", "contains_key"];

pub fn few(index: &methods::Index, search: &Search) -> bool {
    let List::Own(field) = &search.list else { return false };
    let owner = search.function.rsplit_once("::").map_or("", |(owner, _)| owner);
    index.field(owner, field).is_some_and(small)
}

pub fn small(kind: &str) -> bool {
    let mut kind = kind.trim_start_matches('&').trim();
    if kind.starts_with('\'') {
        kind = kind.split_once(' ').map_or(kind, |(_, rest)| rest.trim());
    }
    let kind = kind.trim_start_matches("mut ").trim();
    let ends = kind.strip_prefix('[').and_then(|inside| inside.rsplit_once(';'));
    base(kind) == "ArrayVec" || ends.is_some_and(|(_, length)| length.matches(']').count() == 1)
}

fn written_out(view: &View, given: u32) -> bool {
    let inner = view
        .field(given, "value")
        .filter(|_| view.kind(given) == "reference_expression");
    view.kind(inner.unwrap_or(given)) == "array_expression"
}

pub fn given_few(view: &View, pass: &Pass) -> bool {
    let place = |closure: &u32| {
        let given = view
            .field(*closure, "parameters")
            .map(|list| view.children(list))
            .unwrap_or_default();
        given.iter().position(|one| {
            view.text(*one)
                .split(':')
                .next()
                .is_some_and(|name| name.trim() == pass.walked)
        })
    };
    let mut around = std::iter::successors(view.parent(pass.body), |at| view.parent(*at));
    let Some((closure, at)) = around.find_map(|node| {
        let at = Some(node)
            .filter(|node| view.kind(*node) == "closure_expression")
            .as_ref()
            .and_then(place)?;
        Some((node, at))
    }) else {
        return false;
    };
    let held = view
        .parent(closure)
        .filter(|held| view.kind(*held) == "let_declaration");
    let name = held
        .and_then(|held| view.field(held, "pattern"))
        .map(|name| view.text(name));
    let Some((name, function)) = name.zip(outer_function(view, closure)) else {
        return false;
    };
    let calls: Vec<u32> = view
        .below(function)
        .filter(|node| {
            view.kind(*node) == "call_expression"
                && view.field(*node, "function").is_some_and(|on| view.text(on) == name)
        })
        .collect();
    !calls.is_empty()
        && calls.iter().all(|call| {
            arguments(view, *call)
                .get(at)
                .is_some_and(|given| written_out(view, *given))
        })
}

fn looks_up(view: &View, node: u32, keys: &[&str]) -> bool {
    calls(view, node).into_iter().any(|call| {
        callee(view, call).is_some_and(|name| LOOKUPS.contains(&name))
            && arguments(view, call)
                .into_iter()
                .any(|given| keys.iter().any(|key| reads(view, given, key)))
    })
}

fn holds(view: &View, outer: u32, node: u32) -> bool {
    std::iter::successors(Some(node), |at| view.parent(*at)).any(|at| at == outer)
}

fn leaves_when_found(view: &View, node: u32, keys: &[&str]) -> bool {
    let test = match view.kind(node) {
        "if_expression" => view.field(node, "condition"),
        "match_expression" => view.field(node, "value"),
        _ => None,
    };
    test.is_some_and(|test| looks_up(view, test, keys))
        && view.below(node).any(|inner| view.kind(inner) == "return_expression")
}

pub fn only_when_missed(view: &View, scan: u32, keys: &[&str]) -> bool {
    let mut at = scan;
    while let Some(around) = view.parent(at) {
        let (test, rest) = match view.kind(around) {
            "match_expression" => (view.field(around, "value"), view.field(around, "body")),
            "if_expression" => (view.field(around, "condition"), view.field(around, "alternative")),
            "let_declaration" => (view.field(around, "value"), view.field(around, "alternative")),
            _ => (None, None),
        };
        let missed = rest.is_some_and(|rest| holds(view, rest, scan));
        if missed && test.is_some_and(|test| looks_up(view, test, keys)) {
            return true;
        }
        let before = view.children(around).iter().take_while(|child| **child != at);
        let mut before = before.map(|child| match view.kind(*child) {
            "expression_statement" => view.children(*child).first().copied().unwrap_or(*child),
            _ => *child,
        });
        if view.kind(around) == "block" && before.any(|child| leaves_when_found(view, child, keys)) {
            return true;
        }
        if view.kind(around) == "function_item" {
            return false;
        }
        at = around;
    }
    false
}

pub fn after_a_lookup(view: &View, scan: u32) -> bool {
    let around = std::iter::successors(view.parent(scan), |at| view.parent(*at));
    let mut otherwise = around.filter(|node| {
        view.kind(*node) == "call_expression" && matches!(callee(view, *node), Some("or_else" | "unwrap_or_else"))
    });
    otherwise.any(|call| {
        let first = receiver(view, call).filter(|first| !view.below(*first).any(|node| node == scan));
        first.is_some_and(|first| {
            calls(view, first)
                .into_iter()
                .any(|call| callee(view, call) == Some("get"))
        })
    })
}

pub fn lent<'f>(view: &View<'f>, body: u32) -> Vec<(&'f str, &'f str)> {
    let given = outer_function(view, body).and_then(|item| view.field(item, "parameters"));
    let changeable = given
        .map(|given| view.children(given))
        .unwrap_or_default()
        .iter()
        .filter(|one| {
            view.field(**one, "type")
                .is_some_and(|kind| view.text(kind).starts_with("&mut "))
        });
    let names: Vec<&str> = changeable
        .filter_map(|one| Some(view.text(view.field(*one, "pattern")?)))
        .collect();
    let lent = |given: u32| {
        let text = view.text(given);
        text.strip_prefix("&mut ")
            .or(Some(text).filter(|text| names.contains(text)))
    };
    let each = calls(view, body)
        .into_iter()
        .filter_map(|call| Some((callee(view, call)?, arguments(view, call))));
    each.flat_map(|(to, given)| {
        given
            .into_iter()
            .filter_map(lent)
            .map(move |list| (to, list))
            .collect::<Vec<_>>()
    })
    .collect()
}
