//! `pure-parsers.mts`: local functions that only parse text, followed through the local functions they call.
use crate::typescript::rules::repeated_runs::{called_member, is_function, member_name};
use crate::typescript::rules::repeated_work::files::is_json_parse;
use crate::typescript::rules::repeated_work::{code_nodes, first_def, is_const_declarator, plain};
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::Node;

const PARSING_METHODS: &[&str] = &["exec", "match", "matchAll", "replace", "replaceAll", "split"];
const TEXT_METHODS: &[&str] = &[
    "at",
    "charAt",
    "endsWith",
    "filter",
    "flatMap",
    "includes",
    "indexOf",
    "join",
    "lastIndexOf",
    "map",
    "padEnd",
    "padStart",
    "slice",
    "startsWith",
    "substring",
    "test",
    "toLowerCase",
    "toUpperCase",
    "trim",
    "trimEnd",
    "trimStart",
];
const EFFECTS: &[&str] = &[
    "AssignmentExpression",
    "AwaitExpression",
    "NewExpression",
    "ThisExpression",
    "UpdateExpression",
    "YieldExpression",
];

pub struct Verdict {
    pub pure: bool,
    pub parses: bool,
}

struct Step<'v> {
    pure: bool,
    parses: bool,
    local: Option<Node<'v>>,
}

/// `localFunction`: the function declared, or held by a `const`, under the name of the callee.
pub fn local_function<'s>(scopes: &Scopes<'_, 's>, callee: Node<'s>) -> Option<Node<'s>> {
    if !callee.is("Identifier") {
        return None;
    }
    let node = first_def(scopes, callee)?.node;
    if node.is("FunctionDeclaration") {
        return Some(node);
    }
    node.node("init")
        .filter(|init| is_const_declarator(node) && is_function(*init))
}

fn reads_outer_state(scopes: &Scopes, function: Node, node: Node) -> bool {
    if !node.is("Identifier") {
        return false;
    }
    let Some(definition) = first_def(scopes, node) else {
        return false;
    };
    let inside = function.contains(definition.name);
    let fixed = definition.kind == DefKind::FunctionName
        || (definition.kind == DefKind::Variable && is_const_declarator(definition.node));
    !(inside || fixed)
}

fn call_step<'s>(scopes: &Scopes<'_, 's>, call: Node<'s>) -> Step<'s> {
    let callee = call.node("callee");
    if callee.is_some_and(|callee| is_json_parse(scopes, plain(callee))) {
        return Step {
            pure: true,
            parses: true,
            local: None,
        };
    }
    if let Some(member) = called_member(call) {
        let name = member_name(member).unwrap_or_default();
        let name = name.as_str();
        return Step {
            pure: PARSING_METHODS.contains(&name) || TEXT_METHODS.contains(&name),
            parses: PARSING_METHODS.contains(&name),
            local: None,
        };
    }
    let local = callee.and_then(|callee| local_function(scopes, callee));
    Step {
        pure: local.is_some(),
        parses: false,
        local,
    }
}

fn body_steps<'s>(scopes: &Scopes<'_, 's>, function: Node<'s>) -> Vec<Step<'s>> {
    let Some(body) = function.node("body") else {
        return Vec::new();
    };
    let mut steps = Vec::new();
    for node in code_nodes(body) {
        if EFFECTS.contains(&node.kind()) || reads_outer_state(scopes, function, node) {
            steps.push(Step {
                pure: false,
                parses: false,
                local: None,
            });
        } else if node.is("CallExpression") {
            steps.push(call_step(scopes, node));
        }
    }
    steps
}

/// `parserVerdict`: whether the function and the local functions it calls are pure, and whether they parse.
pub fn parser_verdict(scopes: &Scopes, function: Node) -> Verdict {
    let mut seen = vec![function];
    let mut index = 0;
    let mut pure = true;
    let mut parses = false;
    while index < seen.len() {
        for step in body_steps(scopes, seen[index]) {
            pure &= step.pure;
            parses |= step.parses;
            if let Some(local) = step.local.filter(|local| !seen.contains(local)) {
                seen.push(local);
            }
        }
        index += 1;
    }
    Verdict {
        pure,
        parses: pure && parses,
    }
}
