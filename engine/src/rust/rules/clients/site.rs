use crate::rust::bindings::Bindings;
use crate::rust::rules::crates::resolved;
use crate::rust::rules::support::{View, arguments, callee, outer_function, receiver};
use std::collections::HashSet;

const SHORTCUTS: &[&str] = &[
    "reqwest::get",
    "reqwest::blocking::get",
    "ureq::get",
    "ureq::post",
    "ureq::put",
    "ureq::delete",
    "ureq::head",
    "ureq::patch",
];
const DIRECT: &[&str] = &[
    "reqwest::Client::new",
    "reqwest::Client::default",
    "reqwest::blocking::Client::new",
    "reqwest::blocking::Client::default",
    "ureq::Agent::new",
    "ureq::Agent::new_with_defaults",
    "ureq::agent",
    "ureq::Agent::new_with_config",
];
const BUILDERS: &[&str] = &[
    "reqwest::Client::builder",
    "reqwest::ClientBuilder::new",
    "reqwest::blocking::Client::builder",
    "reqwest::blocking::ClientBuilder::new",
    "ureq::AgentBuilder::new",
    "ureq::Agent::config_builder",
    "ureq::builder",
];
const SESSIONS: &[&str] = &["cookie_store", "cookie_provider"];
const HANDS_ON: &[&str] = &[
    "unwrap",
    "expect",
    "unwrap_or_default",
    "unwrap_or_else",
    "map_err",
    "context",
    "with_context",
    "into",
];

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Fate {
    Used,
    Returned,
    Kept,
}

pub struct Creation {
    pub node: u32,
    pub path: String,
    pub shortcut: bool,
    pub fate: Fate,
    pub binding: Option<u32>,
}

fn root_of(view: &View, call: u32) -> u32 {
    let mut root = call;
    while let Some(inner) = receiver(view, root) {
        root = inner;
    }
    root
}

fn hands_on(view: &View, mut at: u32) -> u32 {
    while let Some(parent) = view.parent(at) {
        at = match view.kind(parent) {
            "try_expression" | "await_expression" | "parenthesized_expression" | "reference_expression" => parent,
            "field_expression" if view.field(parent, "value") == Some(at) => {
                let call = view
                    .parent(parent)
                    .filter(|call| view.field(*call, "function") == Some(parent));
                match call {
                    Some(call) if callee(view, call).is_some_and(|name| HANDS_ON.contains(&name)) => call,
                    _ => return at,
                }
            }
            _ => return at,
        };
    }
    at
}

fn method_on<'f>(view: &View<'f>, node: u32) -> Option<&'f str> {
    let parent = view
        .parent(node)
        .filter(|parent| view.kind(*parent) == "field_expression")?;
    let call = view
        .parent(parent)
        .filter(|call| view.field(*call, "function") == Some(parent))?;
    callee(view, call).filter(|_| view.field(parent, "value") == Some(node))
}

fn returned(view: &View, mut at: u32) -> bool {
    while let Some(parent) = view.parent(at) {
        match view.kind(parent) {
            "return_expression" => return true,
            "block" => {
                if view.children(parent).last() != Some(&at) {
                    return false;
                }
                let owner = view.parent(parent).map(|owner| view.kind(owner));
                match owner {
                    Some("function_item") => return true,
                    Some("if_expression" | "else_clause" | "match_arm") => {}
                    _ => return false,
                }
            }
            "arguments" => {
                let wraps = view.parent(parent).and_then(|call| callee(view, call));
                if !matches!(wraps, Some("Ok" | "Some" | "new")) {
                    return false;
                }
            }
            "call_expression"
            | "if_expression"
            | "else_clause"
            | "match_expression"
            | "match_arm"
            | "match_block"
            | "expression_statement" => {}
            _ => return false,
        }
        at = parent;
    }
    false
}

fn bound_by(view: &View, value: u32) -> Option<u32> {
    let holder = view.parent(value)?;
    if !matches!(view.kind(holder), "let_declaration" | "let_condition") || view.field(holder, "value") != Some(value) {
        return None;
    }
    let pattern = view.field(holder, "pattern")?;
    view.below(pattern).rev().find(|node| view.kind(*node) == "identifier")
}

pub fn uses(view: &View, bindings: &Bindings, binding: u32) -> Vec<u32> {
    let Some(function) = outer_function(view, binding) else {
        return Vec::new();
    };
    let read = |node: &u32| *node != binding && bindings.resolve(*node).is_some_and(|found| found.node == binding);
    view.below(function)
        .filter(|node| view.kind(*node) == "identifier")
        .filter(read)
        .collect()
}

fn fate_of_binding(view: &View, bindings: &Bindings, binding: u32) -> Fate {
    let mut fate = None;
    for used in uses(view, bindings, binding) {
        let one = match method_on(view, used) {
            Some("clone") => Fate::Kept,
            Some(_) => Fate::Used,
            None => {
                let parent = view.parent(used).unwrap_or(used);
                let lent = view.kind(parent) == "reference_expression"
                    && view.parent(parent).is_some_and(|list| view.kind(list) == "arguments");
                if lent {
                    Fate::Used
                } else if returned(view, used) {
                    Fate::Returned
                } else {
                    Fate::Kept
                }
            }
        };
        if one != Fate::Used {
            return one;
        }
        fate = Some(one);
    }
    fate.unwrap_or(Fate::Kept)
}

fn has_a_loop(view: &View, name: &str) -> bool {
    view.all().any(|function| {
        view.kind(function) == "function_item"
            && view
                .field(function, "name")
                .is_some_and(|other| view.text(other) == name)
            && view.below(function).any(|node| {
                matches!(
                    view.kind(node),
                    "for_expression" | "while_expression" | "loop_expression"
                )
            })
    })
}

pub fn lent_to_a_loop(view: &View, used: u32) -> bool {
    let reference = view
        .parent(used)
        .filter(|parent| view.kind(*parent) == "reference_expression");
    let list = reference
        .and_then(|reference| view.parent(reference))
        .filter(|list| view.kind(*list) == "arguments");
    let call = list.and_then(|list| view.parent(list));
    call.and_then(|call| callee(view, call))
        .is_some_and(|name| has_a_loop(view, name))
}

pub fn fate(view: &View, bindings: &Bindings, made: u32) -> (Fate, Option<u32>) {
    let value = hands_on(view, made);
    if method_on(view, value).is_some() {
        return (Fate::Used, None);
    }
    if let Some(binding) = bound_by(view, value) {
        return (fate_of_binding(view, bindings, binding), Some(binding));
    }
    let lent = view
        .parent(value)
        .is_some_and(|parent| view.kind(parent) == "arguments" && view.kind(value) == "reference_expression");
    let fate = if lent {
        Fate::Used
    } else if returned(view, value) {
        Fate::Returned
    } else {
        Fate::Kept
    };
    (fate, None)
}

fn varies(view: &View, bindings: &Bindings, node: u32, seen: &mut HashSet<u32>) -> bool {
    view.below(node)
        .filter(|inner| view.kind(*inner) == "identifier")
        .any(|inner| {
            let Some(binding) = bindings.resolve(inner) else {
                return false;
            };
            if !seen.insert(binding.node) {
                return false;
            }
            match view.kind(binding.holder) {
                "parameter" | "closure_parameters" | "for_expression" => true,
                _ => {
                    let value = view.field(binding.holder, "value");
                    value.is_some_and(|value| varies(view, bindings, value, seen))
                        || filled(view, bindings, binding.node)
                            .into_iter()
                            .any(|with| varies(view, bindings, with, seen))
                }
            }
        })
}

fn filled(view: &View, bindings: &Bindings, binding: u32) -> Vec<u32> {
    let mut with = Vec::new();
    for used in uses(view, bindings, binding) {
        let parent = view.parent(used).unwrap_or(used);
        let assigned = view.kind(parent) == "assignment_expression" && view.field(parent, "left") == Some(used);
        let called = method_on(view, used).and(view.parent(parent));
        let changed = if assigned { Some(parent) } else { called };
        let lent = view.kind(parent) == "reference_expression" && view.text(parent).starts_with("&mut ");
        if let Some(list) = view
            .parent(parent)
            .filter(|list| lent && view.kind(*list) == "arguments")
        {
            with.push(list);
        }
        let Some(changed) = changed else { continue };
        with.extend(view.field(changed, "right"));
        with.extend(view.field(changed, "arguments"));
        let mut at = changed;
        while let Some(outer) = view.parent(at).filter(|outer| view.kind(*outer) != "function_item") {
            with.extend(match view.kind(outer) {
                "if_expression" => view.field(outer, "condition"),
                "match_expression" => view.field(outer, "value"),
                _ => None,
            });
            at = outer;
        }
    }
    with
}

fn chain_of_calls(view: &View, call: u32) -> Vec<u32> {
    std::iter::successors(Some(call), |at| receiver(view, *at))
        .filter(|at| view.kind(*at) == "call_expression")
        .collect()
}

fn of_this_call(view: &View, bindings: &Bindings, build: u32) -> bool {
    let mut parts = chain_of_calls(view, build);
    let root = root_of(view, build);
    if let Some(binding) = bindings.resolve(root) {
        let mut with: Vec<u32> = view.field(binding.holder, "value").into_iter().collect();
        with.extend(filled(view, bindings, binding.node));
        parts.extend(
            with.iter()
                .flat_map(|one| view.below(*one))
                .filter(|one| view.kind(*one) == "call_expression"),
        );
        let mut seen = HashSet::from([binding.node]);
        if with.iter().any(|one| varies(view, bindings, *one, &mut seen)) {
            return true;
        }
    }
    let mut seen = HashSet::new();
    parts.iter().any(|part| {
        let session = callee(view, *part).is_some_and(|name| SESSIONS.contains(&name));
        session
            || arguments(view, *part)
                .into_iter()
                .any(|given| varies(view, bindings, given, &mut seen))
    })
}

fn builds_from(view: &View, bindings: &Bindings, call: u32) -> Option<String> {
    let mut root = root_of(view, call);
    if let Some(binding) = bindings.resolve(root) {
        let value = view.field(binding.holder, "value")?;
        root = view
            .below(value)
            .find(|node| view.kind(*node) == "call_expression" && receiver(view, *node).is_none())?;
    }
    resolved(view, root).filter(|path| BUILDERS.contains(&path.as_str()))
}

pub fn creation(view: &View, bindings: &Bindings, call: u32) -> Option<Creation> {
    let (path, shortcut) = if receiver(view, call).is_some() {
        if callee(view, call) != Some("build") {
            return None;
        }
        (builds_from(view, bindings, call)?, false)
    } else {
        let path = resolved(view, call)?;
        let shortcut = SHORTCUTS.contains(&path.as_str());
        if !shortcut && !DIRECT.contains(&path.as_str()) {
            return None;
        }
        (path, shortcut)
    };
    if !shortcut && of_this_call(view, bindings, call) {
        return None;
    }
    let (fate, binding) = if shortcut {
        (Fate::Used, None)
    } else {
        fate(view, bindings, call)
    };
    Some(Creation {
        node: call,
        path,
        shortcut,
        fate,
        binding,
    })
}
