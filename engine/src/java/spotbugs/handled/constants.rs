//! What a value is when FindSecBugs looks at a call: a text javac writes into the class file, a `+` of known texts, or
//! a local that is only ever given one and the same known text with `=`. A field that is not a compile-time constant
//! and a method call are unknown.
use super::super::Context;
use super::super::crypto::material::constant_variable;
use super::super::observed::{BODIES, always_before, local_values};
use crate::engine::source::{ancestor, named_children, walk};
use crate::java::types::expr::{Binding, unwrap};
use tree_sitter::Node;

const DEPTH: usize = 8;

/// The text of a compile-time `String` constant: a literal, a `+` of constants, a constant field or `final` local,
/// with or without a cast.
pub fn compile_time(context: &Context, node: Node) -> Option<String> {
    let mut node = unwrap(node);
    while node.kind() == "cast_expression" {
        node = unwrap(node.child_by_field_name("value")?);
    }
    context
        .resolver
        .constant_string(node)
        .or_else(|| context.resolver.constant_string(constant_variable(context, node)?))
}

/// Whether javac folds the node away: a literal of any type or a compile-time text.
pub fn literal(context: &Context, node: Node) -> bool {
    node.kind().ends_with("_literal")
        || matches!(node.kind(), "true" | "false")
        || compile_time(context, node).is_some()
}

/// The text a value is known to hold where it is used.
pub fn known(context: &Context, node: Node) -> Option<String> {
    held(context, node, 0)
}

fn held(context: &Context, node: Node, depth: usize) -> Option<String> {
    if let Some(text) = compile_time(context, node) {
        return Some(text);
    }
    let node = unwrap(node);
    if depth > DEPTH {
        return None;
    }
    if node.kind() == "binary_expression" && context.resolver.type_is(node, "java.lang.String") {
        let left = held(context, node.child_by_field_name("left")?, depth + 1)?;
        return Some(left + &held(context, node.child_by_field_name("right")?, depth + 1)?);
    }
    let name = context.text(node);
    let local = node.kind() == "identifier" && matches!(context.resolver.binding(node, name), Some(Binding::Local(_)));
    if !local {
        return None;
    }
    let given = local_values(context, node, name);
    if parameter(context, node, name) && !given.iter().any(|value| assigned_before(*value, node)) {
        return None;
    }
    let mut texts = given.into_iter().map(|value| held(context, value, depth + 1));
    let first = texts.next()??;
    let same = texts.all(|text| text.as_ref() == Some(&first));
    (same && !compounded(context, node, name)).then_some(first)
}

/// Whether the method changes the local with `+=`.
fn compounded(context: &Context, usage: Node, name: &str) -> bool {
    let mut found = false;
    if let Some(body) = ancestor(usage, BODIES) {
        walk(body, |node| {
            found |= node.kind() == "assignment_expression"
                && node
                    .child_by_field_name("operator")
                    .is_some_and(|operator| context.text(operator) != "=")
                && node
                    .child_by_field_name("left")
                    .is_some_and(|left| context.text(left) == name);
        });
    }
    found
}

fn assigned_before(value: Node, usage: Node) -> bool {
    ancestor(usage, BODIES).is_some_and(|body| {
        value
            .parent()
            .is_some_and(|assignment| always_before(assignment, usage, body))
    })
}

fn parameter(context: &Context, usage: Node, name: &str) -> bool {
    ancestor(usage, BODIES)
        .and_then(|body| body.child_by_field_name("parameters"))
        .map_or_default(named_children)
        .into_iter()
        .any(|part| {
            let written = part.child_by_field_name("name").unwrap_or(part);
            context.text(written) == name
        })
}
