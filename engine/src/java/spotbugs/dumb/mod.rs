//! SpotBugs' DumbMethods, DumbMethodInvocations and URLProblems detectors, one family of patterns per module.
mod boxing;
pub(crate) mod calls;
pub(super) mod found;
pub(super) mod numbers;
pub(super) mod order;
pub(super) mod ranges;
mod threads;
mod urls;

use super::idioms::{Compiled, compiled};
use super::{Context, place, puzzlers, singles};
use crate::engine::source::children;
use crate::java::types::scope::TYPE_DECLARATIONS;
use found::Findings;
use tree_sitter::Node;

pub const URLS: &[&str] = &[urls::COLLECTION, urls::BLOCKING];

pub fn dumb<'a>(context: &Context<'a>, class: Node<'a>) {
    let values = context.wants(numbers::PATTERNS)
        || context.wants(ranges::PATTERNS)
        || calls::wanted(context)
        || context.wants(puzzlers::PATTERNS);
    let small = singles::wanted(context);
    if !context.wants(URLS) && !context.wants(boxing::PATTERNS) && !context.wants(threads::PATTERNS) && !values && !small {
        return;
    }
    let body = class
        .child_by_field_name("body")
        .or_else(|| children(class).into_iter().find(|part| part.kind() == "class_body"));
    let Some(body) = body.filter(|_| {
        TYPE_DECLARATIONS.contains(&class.kind())
            || matches!(class.kind(), "object_creation_expression" | "enum_constant")
    }) else {
        return;
    };
    let Some(own) = context.resolver.scope.names.get(&class.id()).cloned() else {
        return;
    };
    let members = place::members(body);
    let mut methods = compiled(context, &own, class);
    order::in_bytecode_order(&mut methods);
    urls::check(context, &own, class, &members, &methods);
    boxing::check(context, &methods);
    threads::check(context, &own, &methods);
    let known = ranges::known::Known::new(context);
    if values {
        constants(context, &own, &methods, &known);
    }
    if small {
        singles::check(context, &own, &methods, &known);
    }
}

/// The patterns about values, bounds and call arguments, reported once per method and message.
fn constants<'a>(context: &Context<'a>, own: &str, methods: &[Compiled<'a>], known: &ranges::known::Known<'_, 'a>) {
    for method in methods {
        let mut found = Findings::default();
        let narrowed = numbers::narrowed(context, method.member, &method.nodes);
        let puzzled = puzzlers::Method::new(context, own, method, &narrowed);
        for node in method.nodes.iter().copied() {
            numbers::check(context, node, &method.label, &narrowed, &mut found);
            calls::check(context, own, method, node, &mut found);
            ranges::check(context, known, own, node, &mut found);
            puzzlers::check(&puzzled, node, &mut found);
        }
        found.report(context, &method.label);
    }
}
