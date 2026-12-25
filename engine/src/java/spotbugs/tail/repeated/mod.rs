mod skip;
mod stack;

use skip::skipped_body;

use super::super::compare::reach;
use super::super::idioms::Compiled;
use super::super::taint::lines;
use super::super::values::conditions::calls::changes;
use super::super::{Context, folds, place};
use crate::engine::source::{children, named_children, parent};
use crate::java::types::expr::{Binding, unwrap};
use std::collections::{HashMap, HashSet};
use tree_sitter::Node;

pub const PATTERN: &str = "RpC_REPEATED_CONDITIONAL_TEST";

fn logical(node: Node<'_>) -> Option<&str> {
    let op = node.child_by_field_name("operator")?.kind();
    matches!(op, "&&" | "||").then_some(op)
}

fn outer(mut node: Node) -> Option<Node> {
    while let Some(up) = parent(node) {
        if up.kind() != "parenthesized_expression" {
            return Some(up);
        }
        node = up;
    }
    None
}

fn terms<'a>(context: &Context, root: Node<'a>, op: &str) -> Vec<Node<'a>> {
    let mut pending = vec![root];
    let mut terms = Vec::new();
    while let Some(node) = pending.pop() {
        let node = unwrap(node);
        if logical(node) == Some(op) {
            pending.extend(node.child_by_field_name("right"));
            pending.extend(node.child_by_field_name("left"));
        } else if let Some(value) = folds::fixed(context, Some(node)) {
            if value == (op == "||") {
                break;
            }
        } else {
            terms.push(node);
        }
    }
    terms
}

fn key(context: &Context, term: Node, allow_prefix: bool) -> Option<String> {
    let mut pending = vec![term];
    let mut text = String::new();
    while let Some(node) = pending.pop() {
        let node = unwrap(node);
        match node.kind() {
            "update_expression"
                if allow_prefix
                    && node.start_byte() == term.start_byte()
                    && matches!(node.child(0)?.kind(), "++" | "--") =>
            {
                let target = node.named_child(0)?;
                if !matches!(
                    context.resolver.binding(target, context.text(target)),
                    Some(Binding::Local(_))
                ) {
                    return None;
                }
                pending.push(target);
            }
            "assignment_expression" | "update_expression" | "object_creation_expression" => return None,
            "line_comment" | "block_comment" => continue,
            "field_access" if node.child_by_field_name("object")?.kind() == "this" => {
                let field = node.child_by_field_name("field")?;
                if matches!(
                    context.resolver.binding(node, context.text(field)),
                    Some(Binding::Local(_))
                ) {
                    text.push_str("this.");
                }
                pending.push(field);
            }
            _ if node.child_count() == 0 => {
                text.push_str(context.text(node));
                text.push('\0');
            }
            _ => {
                text.push_str(node.kind());
                text.push('\0');
                pending.extend(children(node).into_iter().rev());
            }
        }
    }
    Some(text)
}

fn stable(context: &Context, term: Node) -> bool {
    let mut pending = vec![term];
    while let Some(node) = pending.pop() {
        if node.kind() == "method_invocation"
            && changes(context, node)
            && !context
                .resolver
                .resolve_call(node)
                .is_some_and(|call| call.declaring == "java.util.Iterator" && call.method.name == "hasNext")
        {
            return false;
        }
        pending.extend(named_children(node));
    }
    true
}

fn repeated<'a>(context: &Context, terms: &[Node<'a>]) -> Option<(Node<'a>, u8)> {
    let keys: Vec<_> = terms
        .iter()
        .enumerate()
        .map(|(index, &term)| key(context, term, index == 0))
        .collect();
    let mut positions: HashMap<&str, Vec<usize>> = HashMap::new();
    for (second, key) in keys.iter().enumerate() {
        let Some(key) = key else { continue };
        let previous = positions.entry(key).or_default();
        for &first in previous.iter().rev() {
            let width = second - first;
            if second + width > terms.len() {
                break;
            }
            let group = &keys[first..second];
            if group != &keys[second..second + width] || group.iter().any(Option::is_none) {
                continue;
            }
            if !terms[first..second].iter().all(|&term| stable(context, term)) {
                continue;
            }
            let start = terms[first];
            let next = terms[second];
            let end = if next.kind() == "method_invocation" {
                lines::line(context, next)
            } else {
                lines::after(context, next)
            };
            let split = lines::after(context, start) != end;
            let compound = terms[first..second].iter().any(|&term| logical(term).is_some());
            return Some((start, if split || compound { 2 } else { 1 }));
        }
        previous.push(second);
    }
    None
}

fn nested<'a>(context: &Context, node: Node<'a>) -> Option<(Node<'a>, u8)> {
    let mut inner = node.child_by_field_name("consequence")?;
    if inner.kind() == "block" {
        let mut statements = named_children(inner)
            .into_iter()
            .filter(|part| !part.kind().ends_with("comment"));
        inner = statements.next()?;
        if statements.next().is_some() {
            return None;
        }
    }
    if inner.kind() != "if_statement"
        || inner.child_by_field_name("alternative").is_some()
        || node.child_by_field_name("alternative").is_some()
    {
        return None;
    }
    if skipped_body(context, inner) {
        return None;
    }
    let first = unwrap(node.child_by_field_name("condition")?);
    let next = unwrap(inner.child_by_field_name("condition")?);
    if key(context, first, true)? != key(context, next, false)? || folds::fixed(context, Some(first)).is_some() {
        return None;
    }
    stable(context, first).then_some((
        first,
        if context.line(node) == context.line(inner) {
            1
        } else {
            2
        },
    ))
}

fn candidate<'a>(context: &Context, node: Node<'a>) -> Option<(Node<'a>, u8)> {
    match node.kind() {
        "if_statement" => nested(context, node),
        "binary_expression" => {
            let op = logical(node)?;
            if outer(node).and_then(logical) == Some(op) || !stack::fresh(context, node) {
                return None;
            }
            let chain = terms(context, node, op);
            let guard = stack::guard(node);
            let kind = guard.map(|up| up.kind());
            let open = if kind == Some("do_statement") {
                &chain[..chain.len().saturating_sub(1)]
            } else {
                &chain[..]
            };
            let found = repeated(context, open)?;
            let tested = matches!(kind, Some("if_statement" | "while_statement" | "for_statement"));
            if tested && guard.is_some_and(|up| skipped_body(context, up)) {
                return None;
            }
            Some(found)
        }
        _ => None,
    }
}

pub fn check(context: &Context, methods: &[Compiled]) {
    if !context.wants(&[PATTERN]) {
        return;
    }
    for method in methods {
        let mut seen = HashSet::new();
        for &node in &method.nodes {
            let Some((start, priority)) = candidate(context, node) else {
                continue;
            };
            let line = lines::after(context, start);
            if reach::dead(context, start) || !seen.insert((line, priority)) {
                continue;
            }
            let label = &method.label;
            let message = format!("Repeated conditional test in {label}");
            context.report_listed(
                PATTERN,
                start,
                line,
                message,
                place::function(label),
                priority,
                vec![label.clone()],
            );
        }
    }
}
