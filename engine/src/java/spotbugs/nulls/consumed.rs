//! Whether a value is dereferenced by where it stands in the code, without a member of it being named.
use super::super::Context;
use super::paths::strip;
use crate::engine::source::parent;
use crate::java::types::model::Type;
use tree_sitter::Node;

const BOXES: &[&str] = &[
    "java.lang.Integer",
    "java.lang.Long",
    "java.lang.Short",
    "java.lang.Byte",
    "java.lang.Character",
    "java.lang.Double",
    "java.lang.Float",
    "java.lang.Boolean",
];
const PRIMITIVES: &[&str] = &["integral_type", "floating_point_type", "boolean_type"];

fn boxed(context: &Context, node: Node) -> bool {
    matches!(strip(node).kind(), "identifier" | "field_access" | "method_invocation")
        && matches!(
            context.resolver.type_of(node),
            Some(Type::Class(name, _)) if BOXES.contains(&name.as_str())
        )
}

fn primitive(context: &Context, node: Node) -> bool {
    !matches!(context.resolver.type_of(node), Some(Type::Class(..) | Type::Array(_)))
}

/// Whether the value of the node is dereferenced by where it stands: iterated, locked on, switched on or unboxed.
pub fn consumed(context: &Context, node: Node, locks: bool) -> bool {
    let Some(above) = parent(node) else {
        return false;
    };
    let field = |name: &str| above.child_by_field_name(name) == Some(node);
    match above.kind() {
        "enhanced_for_statement" => field("value"),
        "synchronized_statement" => locks && node.kind() == "parenthesized_expression",
        "switch_expression" => field("condition") && !primitive(context, node),
        "binary_expression" => {
            let operator = above
                .child_by_field_name("operator")
                .map_or("", |operator| operator.kind());
            let other = if field("left") {
                above.child_by_field_name("right")
            } else {
                above.child_by_field_name("left")
            };
            match operator {
                "==" | "!=" => {
                    other.is_some_and(|other| strip(other).kind() != "null_literal" && primitive(context, other))
                        && boxed(context, node)
                }
                "+" => {
                    boxed(context, node)
                        && !matches!(
                            context.resolver.type_of(above),
                            Some(Type::Class(name, _)) if name == "java.lang.String"
                        )
                }
                _ => boxed(context, node),
            }
        }
        "unary_expression" | "update_expression" => boxed(context, node),
        "parenthesized_expression" => {
            let around = parent(above).map_or("", |around| around.kind());
            matches!(around, "if_statement" | "while_statement" | "do_statement") && boxed(context, node)
        }
        "ternary_expression" => field("condition") && boxed(context, node),
        "variable_declarator" => {
            let declared = parent(above).and_then(|declaration| declaration.child_by_field_name("type"));
            field("value")
                && declared.is_some_and(|declared| PRIMITIVES.contains(&declared.kind()))
                && boxed(context, node)
        }
        "assignment_expression" => {
            let plain = above
                .child_by_field_name("operator")
                .is_some_and(|operator| operator.kind() == "=");
            let target = above.child_by_field_name("left");
            field("right")
                && (!plain || target.is_some_and(|target| primitive(context, target)))
                && boxed(context, node)
        }
        "return_statement" => {
            let mut current = parent(above);
            while let Some(at) = current {
                match at.kind() {
                    "method_declaration" => {
                        return at
                            .child_by_field_name("type")
                            .is_some_and(|declared| PRIMITIVES.contains(&declared.kind()))
                            && boxed(context, node);
                    }
                    "lambda_expression" | "class_body" => return false,
                    _ => current = parent(at),
                }
            }
            false
        }
        "array_access" => field("index") && boxed(context, node),
        _ => false,
    }
}
