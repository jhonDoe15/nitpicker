//! What Lombok's `@SneakyThrows` and `@Cleanup` wrap written code in, as Error Prone's checks see it after Lombok.
//! `@SneakyThrows` puts the body of a method, after a `this(...)` or `super(...)` call, in a `try` with one
//! `catch (X $ex) { throw lombok.Lombok.sneakyThrow($ex); }` per listed exception, the first one innermost.
//! `@Synchronized` and `@Locked` are in `types::lombok_locks`.
use super::Context;
use super::lombok_rewrites::named;
use crate::engine::source::{children, parent, walk};
use crate::java::helpers::modifiers;
use crate::java::types::model::Type;
use tree_sitter::Node;

const SNEAKY_THROWS: &str = "lombok.SneakyThrows";

fn lombok_annotations<'t>(context: &Context, holder: Node<'t>, name: &str) -> Vec<Node<'t>> {
    if !context.resolver.index.lombok {
        return Vec::new();
    }
    let annotations = modifiers(holder).map(children).unwrap_or_default();
    annotations
        .into_iter()
        .filter(|part| matches!(part.kind(), "marker_annotation" | "annotation") && named(context, *part, &[name]))
        .collect()
}

/// The exceptions `@SneakyThrows` on a method or constructor catches, in the order it lists them (`Throwable` when
/// it lists none); `None` in an entry the engine cannot resolve. Empty without the annotation.
pub fn sneaky_throws(context: &Context, method: Node) -> Vec<Option<String>> {
    let Some(annotation) = lombok_annotations(context, method, SNEAKY_THROWS).into_iter().next() else {
        return Vec::new();
    };
    let mut listed = Vec::new();
    if let Some(arguments) = annotation.child_by_field_name("arguments") {
        walk(arguments, |node| {
            if node.kind() == "class_literal" {
                let kind = node
                    .named_child(0)
                    .and_then(|written| context.resolver.type_node(written));
                listed.push(match kind {
                    Some(Type::Class(name, _)) if name != "?" => Some(name),
                    _ => None,
                });
            }
        });
    }
    if listed.is_empty() {
        listed.push(Some("java.lang.Throwable".to_string()));
    }
    listed
}

/// The method or constructor whose body `block` is.
pub fn body_owner(block: Node) -> Option<Node> {
    let owner = parent(block)?;
    (matches!(block.kind(), "block" | "constructor_body")
        && matches!(owner.kind(), "method_declaration" | "constructor_declaration")
        && owner.child_by_field_name("body") == Some(block))
    .then_some(owner)
}

/// The statements of a body `@SneakyThrows` wraps: all of them after a leading `this(...)` or `super(...)` call.
/// Empty when Lombok leaves the body as written.
pub fn sneaky_wrapped(block: Node) -> Vec<Node> {
    let statements: Vec<Node> = children(block)
        .into_iter()
        .filter(|part| part.is_named() && !part.kind().ends_with("comment"))
        .collect();
    match statements.split_first() {
        Some((first, rest)) if first.kind() == "explicit_constructor_invocation" => rest.to_vec(),
        _ => statements,
    }
}

/// The method or constructor body whose `@SneakyThrows` try holds `node` directly, with no `try`, lambda or class
/// between them, and the method.
pub fn sneaky_try<'t>(context: &Context, node: Node<'t>) -> Option<(Node<'t>, Node<'t>)> {
    let mut previous = node;
    let mut current = parent(node);
    while let Some(at) = current {
        match at.kind() {
            "try_statement" | "try_with_resources_statement" | "lambda_expression" | "class_body" => return None,
            "block" | "constructor_body" => {
                if let Some(owner) = body_owner(at) {
                    let wrapped = sneaky_wrapped(at).contains(&previous) && !sneaky_throws(context, owner).is_empty();
                    return wrapped.then_some((at, owner));
                }
            }
            _ => {}
        }
        previous = at;
        current = parent(at);
    }
    None
}

/// Whether a `@SneakyThrows` try holds `node`, at any depth.
pub fn inside_sneaky(context: &Context, node: Node) -> bool {
    let mut previous = node;
    let mut current = parent(node);
    while let Some(at) = current {
        if let Some(owner) = body_owner(at) {
            if sneaky_wrapped(at).contains(&previous) && !sneaky_throws(context, owner).is_empty() {
                return true;
            }
        }
        previous = at;
        current = parent(at);
    }
    false
}

const CLEANUP: &str = "lombok.Cleanup";

/// The method a `@Cleanup` local variable declaration calls in the `finally` Lombok adds (`close` unless named);
/// `None` without the annotation.
pub fn cleanup_method(context: &Context, declaration: Node) -> Option<String> {
    if declaration.kind() != "local_variable_declaration" {
        return None;
    }
    let annotation = lombok_annotations(context, declaration, CLEANUP).into_iter().next()?;
    let arguments = annotation
        .child_by_field_name("arguments")
        .map(|list| context.text(list))
        .unwrap_or_default();
    Some(arguments.split('"').nth(1).unwrap_or("close").to_string())
}

/// The type of a `@Cleanup` variable: the written type, or the type of the initializer for `var` and `val`.
pub fn cleanup_type(context: &Context, declaration: Node, declarator: Node) -> Option<crate::java::types::model::Type> {
    let written = declaration.child_by_field_name("type")?;
    match context.text(written) {
        "var" | "val" | "lombok.val" => declarator
            .child_by_field_name("value")
            .and_then(|value| context.resolver.type_of(value)),
        _ => context.resolver.declared_type(declaration, Some(declarator)),
    }
}

/// Whether Lombok moves `statement` into the `try` that a `@Cleanup` declaration before it in the same block starts.
pub fn behind_cleanup(context: &Context, statement: Node) -> bool {
    let Some(holder) = parent(statement) else { return false };
    let before = children(holder).into_iter().take_while(|part| *part != statement);
    before.into_iter().any(|part| cleanup_method(context, part).is_some())
}

/// The statements Error Prone sees next to `statement` after Lombok: of `list`, the statements of its block in order,
/// those after the last `@Cleanup` declaration before it up to and with the next `@Cleanup` declaration.
pub fn cleanup_group<'t>(context: &Context, list: &[Node<'t>], statement: Node<'t>) -> Vec<Node<'t>> {
    let Some(at) = list.iter().position(|part| *part == statement) else {
        return list.to_vec();
    };
    let start = list[..at]
        .iter()
        .rposition(|part| cleanup_method(context, *part).is_some())
        .map_or(0, |found| found + 1);
    let end = list[at..]
        .iter()
        .position(|part| cleanup_method(context, *part).is_some())
        .map_or(list.len(), |found| at + found + 1);
    list[start..end].to_vec()
}
