//! The visitors of `no-index-bound-off-by-one`.
use super::super::guard::{fill, leaves, text_of};
use super::forms::{Bound, Kind, bound_of, chain, is_checked, is_paired, reads};
use crate::typescript::rules::Context;
use crate::typescript::rules::support::view::Node;
use std::collections::HashSet;

const RULE: &str = "no-index-bound-off-by-one";
const REJECTS_TOO_LATE: &str = "`{{text}}` lets `{{index}} == {{owner}}.length` through, and `{{owner}}[{{index}}]` is then past the end; reject with `>=` (`>` is right only for an insertion position).";
const ACCEPTS_TOO_MUCH: &str = "`{{text}}` accepts `{{index}} == {{owner}}.length`, and `{{owner}}[{{index}}]` is then past the end; accept with `<` (`<=` is right only for an insertion position).";

struct Env<'a> {
    source: &'a str,
    reported: HashSet<u32>,
    findings: Vec<(u32, u32, String)>,
}

impl Env<'_> {
    fn report(&mut self, found: &Bound, template: &str) {
        if !self.reported.insert(found.bound.index) {
            return;
        }
        let text = text_of(self.source, found.bound);
        let message = fill(
            template,
            &[("text", text), ("index", &found.index), ("owner", &found.owner)],
        );
        self.findings.push((found.bound.start(), found.bound.end(), message));
    }
}

fn following<'v>(node: Node<'v>) -> Vec<Node<'v>> {
    let Some(parent) = node
        .parent()
        .filter(|parent| parent.is("BlockStatement") || parent.is("Program"))
    else {
        return Vec::new();
    };
    let body = parent.nodes("body");
    let at = body
        .iter()
        .position(|statement| *statement == node)
        .map_or(0, |at| at + 1);
    body[at..].to_vec()
}

fn disjunction<'v>(env: &mut Env, test: Node<'v>, after: &[Node<'v>]) {
    let parts = chain(test, "||");
    for (at, part) in parts.iter().enumerate() {
        let Some(found) = bound_of(env.source, *part, Kind::Rejecting) else {
            continue;
        };
        let later: Vec<Node> = parts[at + 1..].iter().chain(after).copied().collect();
        if reads(env.source, &later, &found) && !is_checked(env.source, &found, *part) {
            env.report(&found, REJECTS_TOO_LATE);
        }
    }
}

fn conjunction<'v>(env: &mut Env, test: Node<'v>, body: &[Node<'v>]) {
    let parts = chain(test, "&&");
    let in_loop = test
        .parent()
        .is_some_and(|parent| matches!(parent.kind(), "WhileStatement" | "ForStatement"));
    for (at, part) in parts.iter().enumerate() {
        let Some(found) = bound_of(env.source, *part, Kind::Accepting) else {
            continue;
        };
        let later: Vec<Node> = parts[at + 1..].iter().chain(body).copied().collect();
        if !reads(env.source, &later, &found) {
            continue;
        }
        let checked = if in_loop {
            is_paired(env.source, &found, *part)
        } else {
            is_checked(env.source, &found, *part)
        };
        if !checked {
            env.report(&found, ACCEPTS_TOO_MUCH);
        }
    }
}

fn check_logical(env: &mut Env, node: Node) {
    let Some(parent) = node.parent() else { return };
    if matches!(
        parent.kind(),
        "LogicalExpression" | "IfStatement" | "WhileStatement" | "ForStatement"
    ) {
        return;
    }
    match node.text("operator").as_deref() {
        Some("||") => disjunction(env, node, &[]),
        Some("&&") => conjunction(env, node, &[]),
        _ => {}
    }
}

pub fn check(context: &mut Context) {
    let Some((view, _)) = context.estree else { return };
    let mut env = Env {
        source: context.file.text,
        reported: HashSet::new(),
        findings: Vec::new(),
    };
    for node in view.nodes() {
        match node.kind() {
            "IfStatement" => {
                let (Some(test), Some(consequent)) = (node.node("test"), node.node("consequent")) else {
                    continue;
                };
                let guards = node.node("alternate").is_none() && leaves(consequent);
                let after = if guards { following(node) } else { Vec::new() };
                disjunction(&mut env, test, &after);
                conjunction(&mut env, test, &[consequent]);
            }
            "WhileStatement" => {
                if let (Some(test), Some(body)) = (node.node("test"), node.node("body")) {
                    conjunction(&mut env, test, &[body]);
                }
            }
            "ForStatement" => {
                if let (Some(test), Some(body)) = (node.node("test"), node.node("body")) {
                    conjunction(&mut env, test, &[body]);
                }
            }
            "LogicalExpression" => check_logical(&mut env, node),
            _ => {}
        }
    }
    for (start, end, message) in env.findings {
        context.report_range(RULE, start, Some(end), message);
    }
}
