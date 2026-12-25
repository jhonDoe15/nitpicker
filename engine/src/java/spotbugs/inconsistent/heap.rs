//! Whether the code of a method reads or writes the heap more than once.
//!
//! Measured: when a field is only ever read without the lock, SpotBugs reports it at the medium level only if some
//! method with such a read loads or stores an instance field or an array element at least twice in its class-file
//! code (`getfield`, `putfield`, array loads and stores; static fields and array lengths do not count). javac adds
//! such instructions for array initializers, arguments gathered into a varargs array, `for` over an array, a
//! `switch` over an enum, and a field of an outer object, and an access in a `finally` block counts once per copy
//! javac makes of it (`copies.rs`), reached or not: SpotBugs counts what the class file holds.
use super::super::Context;
use super::super::fields::field_key;
use crate::engine::source::{children, parent};
use crate::java::types::model::{Type, flag};
use crate::java::types::scope::{TYPE_DECLARATIONS, enclosing_types};
use tree_sitter::Node;

/// Whether the code of a method or lambda makes two heap accesses or more.
pub fn busy(context: &Context, unit: Node) -> bool {
    let mut count = 0;
    let Some(body) = unit.child_by_field_name("body") else {
        return false;
    };
    let class = enclosing_types(context.resolver.scope, unit)
        .into_iter()
        .next()
        .unwrap_or_default();
    visit(context, unit, body, &class, &mut count);
    count >= 2
}

fn visit(context: &Context, unit: Node, node: Node, class: &str, count: &mut usize) {
    if *count >= 2 {
        return;
    }
    let made = here(context, node, class);
    if made > 0 {
        *count += made * super::copies::copies(context, node, unit, true);
    }
    for child in children(node) {
        if child.kind() == "lambda_expression"
            || child.kind() == "class_body"
            || TYPE_DECLARATIONS.contains(&child.kind())
        {
            continue;
        }
        visit(context, unit, child, class, count);
    }
}

/// The heap instructions javac makes for the node itself.
fn here(context: &Context, node: Node, class: &str) -> usize {
    match node.kind() {
        "identifier" | "field_access" => field(context, node, class),
        "array_access" => {
            if twice(node) {
                2
            } else {
                1
            }
        }
        "array_initializer" => children(node)
            .into_iter()
            .filter(|element| element.is_named() && element.kind() != "comment")
            .count(),
        "enhanced_for_statement" => usize::from(matches!(
            node.child_by_field_name("value")
                .and_then(|value| context.resolver.type_of(value)),
            Some(Type::Array(_))
        )),
        "switch_expression" | "switch_statement" => usize::from(over_enum(context, node)),
        "method_invocation" | "object_creation_expression" | "explicit_constructor_invocation" => {
            gathered(context, node)
        }
        _ => 0,
    }
}

/// An access to an instance field that javac does not fold to its value; one more to reach an outer object.
fn field(context: &Context, node: Node, class: &str) -> usize {
    let named = |holder: Node| {
        holder.kind() == "field_access"
            && holder
                .child_by_field_name("field")
                .is_some_and(|name| name.id() == node.id())
    };
    if node.kind() == "identifier" && parent(node).is_some_and(named) {
        return 0;
    }
    let Some(key) = field_key(context, node) else { return 0 };
    let Some((_, info)) = context.resolver.index.field(&key.0, &key.1) else {
        return 0;
    };
    let folded = info.flags & flag::FINAL != 0 && info.strict && info.folded.is_some() && node.kind() == "identifier";
    if info.flags & flag::STATIC != 0 || folded {
        return 0;
    }
    let outer = match node.kind() {
        "identifier" => key.0 != class && !context.resolver.index.is_subtype(class, &key.0),
        _ => node
            .child_by_field_name("object")
            .is_some_and(|object| object.kind() == "field_access" && context.text(object).ends_with(".this")),
    };
    usize::from(outer) + if twice(node) { 2 } else { 1 }
}

/// Whether the node is the target of a compound assignment or of `++`/`--`: read and written.
fn twice(node: Node) -> bool {
    let Some(holder) = parent(node) else { return false };
    match holder.kind() {
        "update_expression" => true,
        "assignment_expression" => {
            holder
                .child_by_field_name("left")
                .is_some_and(|left| left.id() == node.id())
                && holder
                    .child_by_field_name("operator")
                    .is_some_and(|operator| operator.kind() != "=")
        }
        _ => false,
    }
}

fn over_enum(context: &Context, node: Node) -> bool {
    let Some(value) = node.child_by_field_name("condition") else {
        return false;
    };
    let Some(Type::Class(name, _)) = context.resolver.type_of(crate::java::types::expr::unwrap(value)) else {
        return false;
    };
    context
        .resolver
        .index
        .get(&name)
        .is_some_and(|info| info.flags & flag::ENUM != 0)
}

/// The arguments javac stores into the array of a varargs call.
fn gathered(context: &Context, call: Node) -> usize {
    let Some(arguments) = call.child_by_field_name("arguments") else {
        return 0;
    };
    let given: Vec<Node> = children(arguments)
        .into_iter()
        .filter(|argument| argument.is_named() && argument.kind() != "comment")
        .collect();
    let resolved = match call.kind() {
        "method_invocation" => context.resolver.resolve_call(call).map(|found| found.method),
        _ => context.resolver.resolve_constructor(call).map(|found| found.method),
    };
    let Some(method) = resolved.filter(|method| method.varargs) else {
        return 0;
    };
    let fixed = method.parameters.len().saturating_sub(1);
    if given.len() == method.parameters.len() {
        let last = given.last().and_then(|argument| context.resolver.type_of(*argument));
        if matches!(last, Some(Type::Array(_)) | Some(Type::Null)) {
            return 0;
        }
    }
    given.len().saturating_sub(fixed)
}
