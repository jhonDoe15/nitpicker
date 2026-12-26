use crate::rust::rules::support::{View, callee, receiver};
use crate::wording::verbs::Act;

const BUILDS: &[&str] = &[
    "send", "set", "add", "put", "check", "write", "close", "complete", "accept", "block",
];
const GENERIC: &[&str] = &[
    "one", "all", "first", "count", "query", "get", "load", "exists", "select", "has", "is",
];
const ASKS: &[&str] = &["get", "head"];

fn calls(view: &View, value: u32) -> Vec<(u32, String)> {
    let mut found = Vec::new();
    let mut at = Some(value);
    while let Some(node) = at {
        at = match view.kind(node) {
            "call_expression" => {
                found.push((node, callee(view, node).unwrap_or_default().to_string()));
                receiver(view, node)
            }
            "field_expression" => view.field(node, "value"),
            "parenthesized_expression" | "reference_expression" | "try_expression" => view
                .children(node)
                .last()
                .copied()
                .filter(|inner| view.kind(*inner) != "await_expression"),
            _ => None,
        };
    }
    found.reverse();
    found
}

pub fn telling(view: &View, value: u32) -> Option<u32> {
    let calls = calls(view, value);
    let is_sent = calls.last().is_some_and(|(_, name)| name == "send");
    let asks = |(_, name): &&(u32, String)| ASKS.contains(&name.as_str());
    if let Some((call, _)) = calls.iter().find(asks).filter(|_| is_sent) {
        return Some(*call);
    }
    let act = |name: &str| Act::of_name(name);
    let last = calls.last().map(|(call, _)| *call);
    let changes = calls.iter().filter(|(call, name)| {
        act(name).is_some_and(Act::is_change) && (Some(*call) == last || !BUILDS.contains(&name.as_str()))
    });
    let mut changes = changes.map(|(call, _)| *call);
    if let Some(call) = changes
        .next()
        .filter(|call| Some(*call) != last || !is_sent || calls.len() == 1)
    {
        return Some(call);
    }
    if let Some(call) = last.filter(|_| is_sent) {
        return Some(call);
    }
    let reads: Vec<&(u32, String)> = calls.iter().filter(|(_, name)| act(name) == Some(Act::Read)).collect();
    let telling = reads.iter().rev().find(|(_, name)| !GENERIC.contains(&name.as_str()));
    telling.or(reads.first()).map(|(call, _)| *call)
}
