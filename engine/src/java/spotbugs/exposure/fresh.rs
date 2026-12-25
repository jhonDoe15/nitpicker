//! Whether an argument of a construction is an object nobody else holds afterwards: made in place, copied,
//! deserialised, or kept in a local that is only filled before the construction and never touched after it.
use super::super::Context;
use crate::engine::source::{ancestor, named_children, parent, walk};
use crate::java::types::expr::{Binding, unwrap};
use crate::java::types::model::Type;
use tree_sitter::Node;

const BODIES: &[&str] = &[
    "method_declaration",
    "constructor_declaration",
    "compact_constructor_declaration",
    "static_initializer",
];
const REPEATING: &[&str] = &[
    "for_statement",
    "enhanced_for_statement",
    "while_statement",
    "do_statement",
    "lambda_expression",
];
const DEPTH: usize = 4;
/// Calls on a local that neither keep it nor hand out a view that writes through to it.
const HARMLESS: &[&str] = &[
    "add",
    "addAll",
    "addFirst",
    "addLast",
    "clear",
    "compute",
    "computeIfAbsent",
    "contains",
    "containsKey",
    "forEach",
    "get",
    "isEmpty",
    "merge",
    "offer",
    "push",
    "put",
    "putAll",
    "putIfAbsent",
    "remove",
    "removeAll",
    "removeIf",
    "retainAll",
    "set",
    "size",
    "sort",
    "stream",
];
/// Calls that only read a number or a flag, which may also sit among the arguments of the construction.
const READS: &[&str] = &["contains", "containsKey", "isEmpty", "size"];
const JSON_READERS: &[&str] = &["com.fasterxml.jackson.", "com.google.gson.", "tools.jackson."];

pub fn fresh(context: &Context, value: Node, site: Node) -> bool {
    made(context, value, site, DEPTH)
}

fn made(context: &Context, value: Node, site: Node, depth: usize) -> bool {
    let value = unwrap(value);
    let Some(depth) = depth.checked_sub(1) else {
        return false;
    };
    match value.kind() {
        "null_literal" | "array_creation_expression" | "array_initializer" => true,
        "object_creation_expression" => jdk_container(context, value),
        "cast_expression" => value
            .child_by_field_name("value")
            .is_some_and(|inner| made(context, inner, site, depth)),
        "ternary_expression" => ["consequence", "alternative"].iter().all(|side| {
            value
                .child_by_field_name(side)
                .is_some_and(|side| made(context, side, site, depth))
        }),
        "method_invocation" => produced(context, value, site, depth),
        "identifier" => local(context, value, site, depth),
        _ => false,
    }
}

/// `new ArrayList<>(...)` and the like: a JDK collection or map of its own.
fn jdk_container(context: &Context, creation: Node) -> bool {
    let body = named_children(creation)
        .into_iter()
        .any(|part| part.kind() == "class_body");
    let made = creation
        .child_by_field_name("type")
        .and_then(|written| context.resolver.type_node(written));
    let index = context.resolver.index;
    !body
        && made.is_some_and(|made| {
            let name = made.name();
            name.starts_with("java.util.")
                && (index.is_subtype(&name, "java.util.Collection") || index.is_subtype(&name, "java.util.Map"))
        })
}

fn produced(context: &Context, call: Node, site: Node, depth: usize) -> bool {
    let name = call
        .child_by_field_name("name")
        .map(|name| context.text(name))
        .unwrap_or_default();
    let resolved = context
        .resolver
        .resolve_call(call)
        .map(|found| found.declaring)
        .unwrap_or_default();
    let written = call
        .child_by_field_name("object")
        .map(|object| context.text(object))
        .unwrap_or_default();
    let owner = if resolved.is_empty() {
        written
    } else {
        resolved.as_str()
    };
    let short = owner.rsplit('.').next().unwrap_or_default();
    let first = || {
        call.child_by_field_name("arguments")
            .and_then(|list| list.named_child(0))
    };
    match (short, name) {
        ("List" | "Set" | "Map", "of" | "copyOf" | "ofEntries") => true,
        ("Arrays", "copyOf" | "copyOfRange") => true,
        ("Stream" | "IntStream" | "LongStream" | "DoubleStream", "toList" | "toArray" | "collect") => true,
        ("Collections", name) if name.starts_with("empty") || name.starts_with("singleton") => true,
        ("Collections", name) if name.starts_with("unmodifiable") => {
            first().is_some_and(|inner| made(context, inner, site, depth))
        }
        (short, "of" | "copyOf") if short.starts_with("Immutable") => true,
        (_, "readValue" | "fromJson") => JSON_READERS.iter().any(|library| owner.starts_with(library)),
        (_, "clone") => {
            owner.starts_with("java.")
                || call
                    .child_by_field_name("object")
                    .and_then(|held| context.resolver.type_of(held))
                    .is_some_and(|kind| matches!(kind, Type::Array(_)))
        }
        _ => false,
    }
}

/// A local declared with a fresh value, never assigned again, whose only other uses are harmless calls on it or
/// loops over it before the construction, none of them in a lambda or class body that may run later.
fn local(context: &Context, usage: Node, site: Node, depth: usize) -> bool {
    let name = context.text(usage);
    if !matches!(context.resolver.binding(usage, name), Some(Binding::Local(..))) {
        return false;
    }
    let Some(body) = ancestor(usage, BODIES) else {
        return false;
    };
    let mut declared = Vec::new();
    let mut uses = Vec::new();
    walk(body, |node| match node.kind() {
        "variable_declarator"
            if node
                .child_by_field_name("name")
                .is_some_and(|written| context.text(written) == name) =>
        {
            declared.push(node)
        }
        "identifier" if context.text(node) == name && node.id() != usage.id() => uses.push(node),
        _ => {}
    });
    let [declarator] = declared[..] else { return false };
    if !declarator
        .child_by_field_name("value")
        .is_some_and(|initial| made(context, initial, site, depth))
    {
        return false;
    }
    let mut around = parent(site);
    while let Some(node) = around.filter(|node| node.id() != body.id()) {
        if REPEATING.contains(&node.kind())
            && !(node.start_byte() <= declarator.start_byte() && declarator.end_byte() <= node.end_byte())
        {
            return false;
        }
        around = parent(node);
    }
    uses.into_iter()
        .filter(|node| declarator.child_by_field_name("name") != Some(*node))
        .all(|node| {
            let among_arguments = node.start_byte() >= site.start_byte() && node.end_byte() <= site.end_byte();
            let allowed = if among_arguments { READS } else { HARMLESS };
            filling(context, node, allowed)
                && (among_arguments || node.end_byte() < site.start_byte())
                && !deferred(node, declarator)
        })
}

/// Whether a lambda or class body holds the use and not the declaration.
fn deferred(usage: Node, declarator: Node) -> bool {
    let mut around = parent(usage);
    while let Some(node) = around {
        let outside = !(node.start_byte() <= declarator.start_byte() && declarator.end_byte() <= node.end_byte());
        if matches!(node.kind(), "lambda_expression" | "class_body") && outside {
            return true;
        }
        around = parent(node);
    }
    false
}

fn filling(context: &Context, usage: Node, allowed: &[&str]) -> bool {
    parent(usage).is_some_and(|above| {
        let called = above.kind() == "method_invocation" && above.child_by_field_name("object") == Some(usage);
        let harmless = called
            && above
                .child_by_field_name("name")
                .is_some_and(|name| allowed.contains(&context.text(name)));
        let looped = above.kind() == "enhanced_for_statement" && above.child_by_field_name("value") == Some(usage);
        harmless || looped
    })
}
