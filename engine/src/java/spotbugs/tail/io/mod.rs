pub(super) mod jdbc;

use super::super::dumb::numbers::values;
use super::super::idioms::Compiled;
use super::super::{Context, folds, place};
use crate::engine::source::{named_children, parent};
use crate::java::types::expr::unwrap;
use tree_sitter::Node;

pub const APPEND: &str = "IO_APPENDING_TO_OBJECT_OUTPUT_STREAM";

fn resource<'a>(context: &Context, usage: Node<'a>) -> Option<Node<'a>> {
    if usage.kind() != "identifier" {
        return None;
    }
    let name = context.text(usage);
    if context.resolver.binding_from(usage, name)?.1 != "resource" {
        return None;
    }
    std::iter::successors(parent(usage), |node| parent(*node))
        .filter_map(|node| node.child_by_field_name("resources"))
        .flat_map(named_children)
        .find(|item| {
            item.child_by_field_name("name")
                .is_some_and(|key| context.text(key) == name)
        })?
        .child_by_field_name("value")
}

fn source<'a>(context: &Context, value: Node<'a>) -> Node<'a> {
    let mut at = unwrap(value);
    while let Some(stored) = resource(context, at).or_else(|| values::local_value(context, at)) {
        if stored.end_byte() > at.start_byte() {
            break;
        }
        at = unwrap(stored);
    }
    at
}

fn arguments(node: Node) -> Vec<Node> {
    node.child_by_field_name("arguments")
        .into_iter()
        .flat_map(named_children)
        .filter(|part| !part.is_extra())
        .collect()
}

fn creates(context: &Context, node: Node, class: &str) -> bool {
    node.kind() == "object_creation_expression"
        && !named_children(node).iter().any(|part| part.kind() == "class_body")
        && context.resolver.type_of(node).is_some_and(|kind| kind.name() == class)
}

fn wraps(context: &Context, node: Node) -> bool {
    if node.kind() != "explicit_constructor_invocation" {
        return creates(context, node, "java.io.ObjectOutputStream");
    }
    node.child_by_field_name("constructor")
        .is_some_and(|word| word.kind() == "super")
        && context
            .resolver
            .resolve_delegation(node)
            .is_some_and(|call| call.declaring == "java.io.ObjectOutputStream")
}

fn appending(context: &Context, stream: Node) -> bool {
    let mut at = source(context, stream);
    while creates(context, at, "java.io.BufferedOutputStream") {
        let args = arguments(at);
        let [inner] = args.as_slice() else { return false };
        at = source(context, *inner);
    }
    if !creates(context, at, "java.io.FileOutputStream") {
        return false;
    }
    let args = arguments(at);
    matches!(args.as_slice(), [_, flag] if folds::fixed(context, Some(source(context, *flag))) == Some(true))
}

pub fn check(context: &Context, methods: &[Compiled]) {
    let streams = context.wants(&[APPEND]);
    let queries = context.wants(&[jdbc::RESULT, jdbc::PARAMETER]);
    if !streams && !queries {
        return;
    }
    for method in methods {
        let mut seen = std::collections::HashSet::new();
        for &node in &method.nodes {
            if queries && node.kind() == "method_invocation" {
                jdbc::check(context, node, &method.label, &mut seen);
            }
            if !streams || !wraps(context, node) {
                continue;
            }
            let args = arguments(node);
            if let [stream] = args.as_slice()
                && appending(context, *stream)
            {
                let label = &method.label;
                let message = format!("Doomed attempt to append to an object output stream in {label}");
                context.report_listed(
                    APPEND,
                    node,
                    context.line(node),
                    message,
                    place::function(label),
                    1,
                    vec![label.clone()],
                );
            }
        }
    }
}
