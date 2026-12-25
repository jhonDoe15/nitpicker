//! BadInstanceof: an `instanceof` whose operand type already is a subtype of the tested type.
//!
//! Error Prone words the finding by whether its nullness dataflow knows the operand is non-null; where the engine's
//! port of that analysis is not sure, the file goes back to Error Prone.
use super::Context;
use super::fixes::Fix;
use super::flow_nullness::{self, Answer, Nullness};
use crate::engine::nodes::java_kinds::Tag;
use crate::engine::source::Up;
use crate::engine::source::{children, named_children};
use crate::java::types::model::Type;
use tree_sitter::Node;

/// The tested type's node: `right`, or the type inside a type pattern (a record pattern has none).
fn tested_node(expression: Node) -> Option<Node> {
    if let Some(written) = expression.child_by_field_name("right") {
        return Some(written);
    }
    let pattern = expression
        .child_by_field_name("pattern")
        .filter(|pattern| pattern.kind() == "type_pattern")?;
    named_children(pattern)
        .into_iter()
        .find(|inner| inner.kind() != "modifiers" && !inner.kind().ends_with("comment"))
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
        (Type::Array(_), Type::Class(name, _)) => matches!(
            name.as_str(),
            "java.lang.Object" | "java.lang.Cloneable" | "java.io.Serializable"
        ),
        (Type::Class(a, _), Type::Class(b, _)) => a == b || context.resolver.index.is_subtype(a, b),
        _ => false,
    }
}

pub fn bad_instanceof(context: &Context, node: Node) {
    if node.tag() != "instanceof_expression" {
        return;
    }
    let (Some(left), Some(written)) = (node.child_by_field_name("left"), tested_node(node)) else {
        return;
    };
    let (Some(operand), Some(tested)) = (context.resolver.type_of(left), context.resolver.type_node(written)) else {
        if super::equality::in_guard(node) {
            context.hand_back("BadInstanceof", node);
        }
        return;
    };
    if !subtype(context, &operand.erased(), &tested.erased()) {
        return;
    }
    let expression = context.text(left);
    let sub = super::object_to_string::pretty(context, node, &operand);
    let sup = context.text(written);
    let Some(token) = children(node).into_iter().find(|part| part.kind() == "instanceof") else {
        return;
    };
    let Answer::Known(nullness) = flow_nullness::nullness(context, left) else {
        return context.hand_back("BadInstanceof", node);
    };
    if nullness == Nullness::NonNull {
        let message = format!(
            "`{expression}` is a non-null instance of {sub} which is a subtype of {sup}, so this check is always true."
        );
        context.report_fixed("BadInstanceof", node, token.start_byte(), &message, &[]);
        return;
    }
    let message = format!(
        "`{expression}` is an instance of {sub} which is a subtype of {sup}, so this is equivalent to a null check."
    );
    let mut fixes = Vec::new();
    if node.child_by_field_name("pattern").is_none() && node.child_by_field_name("name").is_none() {
        let negated = node
            .up()
            .filter(|parent| parent.kind() == "parenthesized_expression")
            .and_then(|parent| parent.up())
            .filter(|outer| outer.kind() == "unary_expression" && context.text(*outer).starts_with('!'));
        fixes.push(match negated {
            Some(outer) => Fix::replace(outer.start_byte(), outer.end_byte(), format!("{expression} == null")),
            None => Fix::replace(node.start_byte(), node.end_byte(), format!("{expression} != null")),
        });
    }
    context.report_fixed("BadInstanceof", node, token.start_byte(), &message, &fixes);
}
