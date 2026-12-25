use crate::rust::bindings::{Bindings, Hint};
use crate::rust::rules::per_item::graph::called;
use crate::rust::rules::support::{View, arguments, bound, callee, receiver};

const READS: &[&str] = &["read_exact", "read_to_end", "read_to_string", "read_line"];

const WRITES: &[&str] = &["write_all"];

const WIDE: &[&str] = &["16", "32", "64", "128"];

const LENDS: &[&str] = &["as_mut", "by_ref", "get_mut", "unwrap", "expect"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Loss {
    Read,
    Written,
}

fn reads_number(name: &str) -> bool {
    let number = name
        .strip_prefix("read_")
        .map(|rest| rest.strip_suffix("_le").unwrap_or(rest));
    number
        .and_then(|number| number.strip_prefix(['u', 'i', 'f']))
        .is_some_and(|width| WIDE.contains(&width))
}

pub fn loss(view: &View, call: u32) -> Option<Loss> {
    receiver(view, call)?;
    if view
        .field(call, "function")
        .is_some_and(|function| view.kind(function) == "generic_function")
    {
        return None;
    }
    let name = callee(view, call)?;
    match arguments(view, call).len() {
        0 if reads_number(name) => Some(Loss::Read),
        1 if READS.contains(&name) => Some(Loss::Read),
        1 if WRITES.contains(&name) => Some(Loss::Written),
        _ => None,
    }
}

fn pins(view: &View, call: u32) -> bool {
    view.field(call, "function")
        .is_some_and(|path| view.text(path).ends_with("Pin::new"))
}

fn start(view: &View, node: u32) -> u32 {
    let mut at = node;
    loop {
        let inner = match view.kind(at) {
            "field_expression" | "reference_expression" => view.field(at, "value"),
            "unary_expression" | "parenthesized_expression" | "try_expression" => view.children(at).last().copied(),
            "call_expression" if callee(view, at).is_some_and(|name| LENDS.contains(&name)) => receiver(view, at),
            "call_expression" if pins(view, at) => arguments(view, at).first().copied(),
            _ => None,
        };
        match inner {
            Some(inner) => at = inner,
            None => return at,
        }
    }
}

fn is_open(view: &View, function: u32, parameter: u32) -> bool {
    let ty = view.field(parameter, "type").map_or("", |ty| view.text(ty));
    let generics = view
        .field(function, "type_parameters")
        .map(|list| view.text(list))
        .unwrap_or_default();
    let generic = generics
        .split(|letter: char| !letter.is_alphanumeric())
        .any(|name| name == ty);
    ty.starts_with('&') || ty.starts_with("Pin<&") || ty.starts_with("impl ") || generic
}

pub fn lent(view: &View, function: u32, node: u32) -> Option<usize> {
    let at = start(view, node);
    let list = view
        .field(function, "parameters")
        .map(|list| view.children(list))
        .unwrap_or_default();
    list.iter()
        .filter(|parameter| view.kind(**parameter) != "attribute_item")
        .position(|parameter| {
            if view.kind(*parameter) == "self_parameter" {
                return view.kind(at) == "self";
            }
            let names = view
                .field(*parameter, "pattern")
                .map(|pattern| bound(view, pattern))
                .unwrap_or_default();
            let named = view.kind(at) == "identifier" && names.iter().any(|name| name == view.text(at));
            named && is_open(view, function, *parameter)
        })
}

pub fn handed(view: &View, call: u32) -> Vec<u32> {
    receiver(view, call).into_iter().chain(arguments(view, call)).collect()
}

pub fn outlives(view: &View, bindings: &Bindings, around: u32, node: u32) -> bool {
    let begins = |node: u32| view.nodes[node as usize].start;
    let at = start(view, node);
    view.kind(at) == "self"
        || bindings
            .resolve(at)
            .is_some_and(|binding| begins(binding.node) < begins(around))
}

pub fn keeps_all(view: &View, call: u32, kept: impl Fn(u32) -> bool) -> bool {
    callee(view, call) == Some("read_to_end") && arguments(view, call).into_iter().any(kept)
}

pub fn target(view: &View, bindings: &Bindings, call: u32) -> Option<String> {
    if let Some(path) = called(view, call) {
        return Some(path);
    }
    let on = receiver(view, call).filter(|on| view.kind(*on) == "identifier")?;
    let Hint::Written(ty) = &bindings.resolve(on)?.hint else {
        return None;
    };
    let holder = ty
        .trim_start_matches('&')
        .trim_start_matches("mut ")
        .split('<')
        .next()?;
    Some(format!("{holder}::{}", callee(view, call)?))
}
