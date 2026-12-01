//! BadInstanceof: an `instanceof` whose operand type already is a subtype of the tested type.
//!
//! Error Prone words the finding by whether its nullness dataflow knows the operand is non-null; here
//! `equality::known_non_null` stands in for that, so the check stays on Error Prone in Java runs.
use super::fixes::Fix;
use super::Context;
use crate::engine::source::{ancestor, children, named_children, walk};
use crate::java::types::expr::Binding;
use crate::java::types::model::Type;
use tree_sitter::Node;

/// The tested type's node: `right`, or the type inside a type pattern (a record pattern has none).
fn tested_node(expression: Node) -> Option<Node> {
    if let Some(written) = expression.child_by_field_name("right") {
        return Some(written);
    }
    let pattern = expression.child_by_field_name("pattern").filter(|pattern| pattern.kind() == "type_pattern")?;
    named_children(pattern).into_iter().find(|inner| inner.kind() != "modifiers" && !inner.kind().ends_with("comment"))
}

/// Whether a value of the erased `from` type is always an instance of the erased `to` type; null is.
fn subtype(context: &Context, from: &Type, to: &Type) -> bool {
    match (from, to) {
        (Type::Null, Type::Class(..) | Type::Array(_)) => true,
        (Type::Array(a), Type::Array(b)) => match (&**a, &**b) {
            (Type::Primitive(x), Type::Primitive(y)) => x == y,
            (Type::Primitive(_), _) | (_, Type::Primitive(_)) => false,
            (a, b) => subtype(context, a, b),
        },
        (Type::Array(_), Type::Class(name, _)) => matches!(name.as_str(), "java.lang.Object" | "java.lang.Cloneable" | "java.io.Serializable"),
        (Type::Class(a, _), Type::Class(b, _)) => a == b || context.resolver.index.is_subtype(a, b),
        _ => false,
    }
}

/// A local declared with a non-null initializer and never assigned again in its method: the one dataflow fact
/// `flow_nullness` lacks that these messages need.
fn initialised_non_null(context: &Context, operand: Node) -> bool {
    let name = context.text(operand);
    if operand.kind() != "identifier" || !matches!(context.resolver.binding(operand, name), Some(Binding::Local(_))) {
        return false;
    }
    let Some(scope) = ancestor(operand, &["method_declaration", "constructor_declaration", "lambda_expression", "static_initializer", "program"]) else { return false };
    let (mut declared, mut reassigned) = (false, false);
    walk(scope, |part| match part.kind() {
        "variable_declarator" if part.child_by_field_name("name").is_some_and(|id| context.text(id) == name) => {
            declared |= part.child_by_field_name("value").is_some_and(|value| super::equality::known_non_null(context, value));
        }
        "assignment_expression" => reassigned |= part.child_by_field_name("left").is_some_and(|left| context.text(left) == name),
        "update_expression" => reassigned |= part.named_child(0).is_some_and(|target| context.text(target) == name),
        _ => {}
    });
    declared && !reassigned
}

pub fn bad_instanceof(context: &Context, node: Node) {
    if node.kind() != "instanceof_expression" {
        return;
    }
    let (Some(left), Some(written)) = (node.child_by_field_name("left"), tested_node(node)) else { return };
    let (Some(operand), Some(tested)) = (context.resolver.type_of(left), context.resolver.type_node(written)) else { return };
    if !subtype(context, &operand.erased(), &tested.erased()) {
        return;
    }
    let expression = context.text(left);
    let sub = super::object_to_string::pretty(context, node, &operand);
    let sup = context.text(written);
    let Some(token) = children(node).into_iter().find(|part| part.kind() == "instanceof") else { return };
    if super::equality::known_non_null(context, left) || initialised_non_null(context, left) {
        let message = format!("`{expression}` is a non-null instance of {sub} which is a subtype of {sup}, so this check is always true.");
        context.report_fixed("BadInstanceof", node, token.start_byte(), &message, &[]);
        return;
    }
    let message = format!("`{expression}` is an instance of {sub} which is a subtype of {sup}, so this is equivalent to a null check.");
    let mut fixes = Vec::new();
    if node.child_by_field_name("pattern").is_none() && node.child_by_field_name("name").is_none() {
        let negated = node
            .parent()
            .filter(|parent| parent.kind() == "parenthesized_expression")
            .and_then(|parent| parent.parent())
            .filter(|outer| outer.kind() == "unary_expression" && context.text(*outer).starts_with('!'));
        fixes.push(match negated {
            Some(outer) => Fix::replace(outer.start_byte(), outer.end_byte(), format!("{expression} == null")),
            None => Fix::replace(node.start_byte(), node.end_byte(), format!("{expression} != null")),
        });
    }
    context.report_fixed("BadInstanceof", node, token.start_byte(), &message, &fixes);
}
