//! What the Checker Framework's flow graph adds around a node, shared by the nullness analyses that run on it:
//! the unboxing a place forces, and the exceptions a step can throw with the handlers they reach.
use super::super::Context;
use crate::engine::source::{named_children, parent};
use crate::java::flow::cfg::{self, unwrap};
use crate::java::types::expr::Receiver;
use crate::java::types::model::{ClassInfo, Field, Type, flag};
use tree_sitter::Node;

fn primitive(context: &Context, node: Node) -> bool {
    matches!(context.resolver.type_of(node), Some(Type::Primitive(_)))
}

pub fn boxed(context: &Context, node: Node) -> bool {
    let name = match context.resolver.type_of(node) {
        Some(Type::Class(name, _)) => name,
        _ => return false,
    };
    matches!(name.as_str(), "java.lang.Integer" | "java.lang.Long" | "java.lang.Short" | "java.lang.Byte" | "java.lang.Character" | "java.lang.Boolean" | "java.lang.Float" | "java.lang.Double")
}

fn primitive_name(kind: Option<Node>) -> bool {
    kind.is_some_and(|kind| matches!(kind.kind(), "integral_type" | "floating_point_type" | "boolean_type"))
}

pub(crate) fn arguments(call: Node) -> Vec<Node> {
    let list: Vec<Node> = call.child_by_field_name("arguments").map(named_children).unwrap_or_default();
    list.into_iter().filter(|argument| !argument.kind().ends_with("comment")).collect()
}

/// Whether an expression has type `String`: `+` then joins text.
pub fn textual(context: &Context, node: Node) -> bool {
    context.resolver.type_of(node).is_some_and(|kind| kind.name() == "java.lang.String")
}

/// Whether the place a boxed value is used in unboxes it: numeric and boolean operators, a comparison with a
/// primitive, an assignment, initializer, index or argument of primitive type, a `switch` selector. A cast or a
/// `return` unboxes too, but Error Prone reports the value from before.
pub fn unboxed_place(context: &Context, node: Node) -> bool {
    if node.kind() == "parenthesized_expression" {
        let selector = parent(node).filter(|around| matches!(around.kind(), "switch_expression" | "switch_statement") && around.child_by_field_name("condition") == Some(node));
        return selector.is_some_and(|switch| !patterned(switch)) && boxed(context, node);
    }
    let mut node = node;
    while let Some(around) = parent(node).filter(|around| around.kind() == "parenthesized_expression") {
        node = around;
    }
    let Some(above) = parent(node) else { return false };
    let field = |name: &str| above.child_by_field_name(name);
    let operator = field("operator").map(|operator| operator.kind());
    let used = match above.kind() {
        "binary_expression" if matches!(operator, Some("&&" | "||")) => false,
        "binary_expression" if matches!(operator, Some("==" | "!=")) => {
            let other = if field("left") == Some(node) { field("right") } else { field("left") };
            other.is_some_and(|other| primitive(context, other))
        }
        "binary_expression" if operator == Some("+") => !textual(context, above),
        "binary_expression" => true,
        "unary_expression" | "update_expression" => true,
        "ternary_expression" => field("condition") != Some(node) && primitive(context, above),
        "assignment_expression" if operator == Some("=") => field("right") == Some(node) && field("left").is_some_and(|left| primitive(context, left)),
        "assignment_expression" => field("left").and_then(|left| context.resolver.type_of(left)).is_none_or(|kind| kind.name() != "java.lang.String"),
        "variable_declarator" => {
            let declared = parent(above).and_then(|declaration| declaration.child_by_field_name("type"));
            field("value") == Some(node) && field("dimensions").is_none() && primitive_name(declared)
        }
        "array_access" => field("index") == Some(node),
        "argument_list" => {
            let Some(call) = parent(above) else { return false };
            let at = arguments(call).iter().position(|actual| *actual == node);
            let formals = context.resolver.call_formals(call).map(|(call, _)| call.method.parameters);
            let Some((at, formals)) = at.zip(formals) else { return false };
            let last = at + 1 >= formals.len();
            match formals.get(at.min(formals.len().saturating_sub(1))) {
                Some(Type::Primitive(_)) => true,
                Some(Type::Array(element)) if last && !matches!(context.resolver.type_of(node), Some(Type::Array(_))) => matches!(**element, Type::Primitive(_)),
                _ => false,
            }
        }
        _ => false,
    };
    used && boxed(context, node)
}

/// The condition of an `if`, a loop or `?:` itself, not an operand of `&&`, `||` or `!` inside it.
pub fn condition(node: Node) -> bool {
    if node.kind() == "ternary_expression" {
        return false;
    }
    let mut place = node;
    while let Some(around) = parent(place).filter(|around| around.kind() == "parenthesized_expression") {
        place = around;
    }
    parent(place).is_some_and(|around| {
        matches!(around.kind(), "if_statement" | "while_statement" | "do_statement" | "for_statement" | "ternary_expression") && around.child_by_field_name("condition") == Some(place)
    })
}

/// Whether a boxed value is unboxed where it is used, also by a cast or a `return` to a primitive type.
fn unboxing(context: &Context, node: Node) -> bool {
    if unboxed_place(context, node) {
        return true;
    }
    let Some(above) = parent(node) else { return false };
    let primitive_result = match above.kind() {
        "cast_expression" => above.child_by_field_name("value") == Some(node) && primitive_name(above.child_by_field_name("type")),
        "return_statement" => {
            let method = crate::engine::source::ancestor(above, &["lambda_expression", "method_declaration", "class_body"]);
            let method = method.filter(|method| method.kind() == "method_declaration" && method.child_by_field_name("dimensions").is_none());
            primitive_name(method.and_then(|method| method.child_by_field_name("type")))
        }
        _ => false,
    };
    primitive_result && boxed(context, node)
}

/// The selector inside the parentheses of a `switch` with type patterns and no `case null`: matching a pattern reads
/// it, so it is non-null from there on.
pub fn selected(node: Node) -> bool {
    if node.kind() == "parenthesized_expression" {
        return false;
    }
    let mut place = node;
    while let Some(around) = parent(place).filter(|around| around.kind() == "parenthesized_expression") {
        place = around;
    }
    parent(place).is_some_and(|switch| {
        matches!(switch.kind(), "switch_expression" | "switch_statement") && switch.child_by_field_name("condition") == Some(place) && patterned(switch)
    })
}

/// A name of a class or a package, such as `java.util.Objects` or its `java.util` in `java.util.Objects.equals(..)`:
/// not a value, so not a node of the flow graph.
pub fn type_name(context: &Context, node: Node) -> bool {
    if !matches!(node.kind(), "identifier" | "field_access") {
        return false;
    }
    let mut place = node;
    loop {
        if matches!(context.resolver.receiver(place), Some(Receiver::Static(_))) {
            return true;
        }
        match parent(place) {
            Some(around) if around.kind() == "field_access" && around.child_by_field_name("object") == Some(place) => place = around,
            _ => return false,
        }
    }
}

/// A `switch` with type patterns and no `case null`: the selector is unboxed inside its parentheses.
fn patterned(switch: Node) -> bool {
    let mut labels = Vec::new();
    crate::engine::source::walk(switch, |node| {
        if node.kind() == "switch_label" && crate::engine::source::ancestor(node, &["switch_expression", "switch_statement"]) == Some(switch) {
            labels.push(node);
        }
    });
    let pattern = labels.iter().any(|label| named_children(*label).iter().any(|part| part.kind().contains("pattern")));
    pattern && !labels.iter().any(|label| named_children(*label).iter().any(|part| part.kind() == "null_literal"))
}

/// The field a field access reads, and whether it goes through a type name.
pub fn field_of<'a>(context: &Context<'a>, access: Node) -> Option<(&'a ClassInfo, &'a Field, bool)> {
    let resolver = context.resolver;
    let name = context.text(access.child_by_field_name("field")?);
    match resolver.receiver(access.child_by_field_name("object")?)? {
        Receiver::Static(owner) => resolver.index.field(&owner, name).map(|(class, field)| (class, field, true)),
        Receiver::Value(Type::Class(owner, _)) => resolver.index.field(&owner, name).map(|(class, field)| (class, field, false)),
        Receiver::Value(_) => None,
    }
}

/// Whether a field access reads a static field or goes through a type name: nothing is dereferenced then.
pub fn field_fixed(context: &Context, access: Node) -> bool {
    match field_of(context, access) {
        Some((_, field, fixed)) => fixed || field.flags & flag::STATIC != 0,
        None => access.child_by_field_name("object").is_none_or(|object| !matches!(context.resolver.receiver(object), Some(Receiver::Value(_)))),
    }
}

/// The exception types a step can throw, as the Checker Framework's flow graph has them: declared exceptions and the
/// unchecked roots for a call, a null pointer exception for a dereference.
pub fn thrown(context: &Context, node: Node) -> Vec<String> {
    let resolver = context.resolver;
    let unchecked = || vec!["java.lang.RuntimeException".to_string(), "java.lang.Error".to_string()];
    let null_pointer = "java.lang.NullPointerException".to_string();
    // Array creation, integral division, unboxing and array access carry the unchecked roots in the Checker
    // Framework's graph, so a handler for `Error` or `Throwable` is live after them.
    let integral_division = node.kind() == "binary_expression"
        && node.child_by_field_name("operator").is_some_and(|operator| matches!(operator.kind(), "/" | "%"))
        && resolver.type_of(node).is_some_and(|kind| matches!(kind.name().as_str(), "int" | "long" | "short" | "byte" | "char"));
    if node.kind() == "array_creation_expression" || integral_division || unboxing(context, node) {
        return unchecked();
    }
    match node.kind() {
        "method_invocation" | "object_creation_expression" | "explicit_constructor_invocation" => match resolver.call_formals(node) {
            Some((call, _)) => {
                let named = |kind: &Type| match kind {
                    Type::Class(name, _) if name != "?" => Some(name.clone()),
                    _ => None,
                };
                let mut all: Vec<String> = call.method.throws.iter().filter_map(named).collect();
                all.extend(unchecked());
                all
            }
            None => unchecked(),
        },
        // A read through `this` cannot throw.
        "field_access" if !field_fixed(context, node) && node.child_by_field_name("object").is_none_or(|object| unwrap(object).kind() != "this") => vec![null_pointer],
        "array_access" => {
            let mut all = vec![null_pointer, "java.lang.ArrayIndexOutOfBoundsException".to_string()];
            all.extend(unchecked());
            all
        }
        "cast_expression" => vec!["java.lang.ClassCastException".to_string()],
        "throw_statement" => {
            let value = named_children(node).into_iter().find(|part| !part.kind().ends_with("comment"));
            let kind = value.and_then(|value| resolver.type_of(value)).map(|kind| kind.name());
            vec![kind.unwrap_or_else(|| "java.lang.Throwable".to_string())]
        }
        _ => Vec::new(),
    }
}

/// The handler blocks an exception of one of these types can reach: in each enclosing `try`, a handler that surely
/// catches it ends the search, one that may catch it does not.
pub fn landings(context: &Context, frames: &[Vec<cfg::Catch>], thrown: &[String]) -> Vec<usize> {
    let resolver = context.resolver;
    let mut found = Vec::new();
    for exception in thrown {
        'frames: for frame in frames {
            for handler in frame {
                if handler.types.is_empty() {
                    found.push(handler.block);
                    break 'frames;
                }
                for written in &handler.types {
                    let Some(caught) = resolver.type_node(*written).map(|kind| kind.name()) else {
                        found.push(handler.block);
                        continue;
                    };
                    if resolver.index.is_subtype(exception, &caught) {
                        found.push(handler.block);
                        break 'frames;
                    }
                    if resolver.index.is_subtype(&caught, exception) {
                        found.push(handler.block);
                    }
                }
            }
        }
    }
    found.sort_unstable();
    found.dedup();
    found
}
