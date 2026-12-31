//! The type a value is converted to where the source writes it down: a declared or assigned variable, the result of a
//! method, and the result of a lambda or a switch that itself stands in one of these.
use super::super::Unchecked;
use super::{climbed, inside_method};
use crate::engine::source::{ancestor, parent};
use crate::java::types::model::Type;
use tree_sitter::Node;

/// The type the value `child`, a part of `holder`, is converted to; nothing when the engine does not know it.
pub fn of(unchecked: &Unchecked, holder: Node, child: Node) -> Option<Type> {
    let resolver = unchecked.resolver;
    match holder.kind() {
        "variable_declarator" if holder.child_by_field_name("value") == Some(child) => {
            let written = parent(holder)?.child_by_field_name("type")?;
            if unchecked.lint.file.text_of(written) == "var" || holder.child_by_field_name("dimensions").is_some() {
                return None;
            }
            resolver.generic_type_node(written)
        }
        "assignment_expression" if holder.child_by_field_name("right") == Some(child) => {
            resolver.type_of(holder.child_by_field_name("left")?)
        }
        "return_statement" if inside_method(holder) => resolver.returned_type(holder),
        "return_statement" => returned(unchecked, ancestor(holder, &["lambda_expression"])?),
        "lambda_expression" if holder.child_by_field_name("body") == Some(child) => returned(unchecked, holder),
        "yield_statement" => of_node(unchecked, ancestor(holder, &["switch_expression"])?),
        "expression_statement" => of_node(unchecked, switch_of(holder)?),
        _ => None,
    }
}

fn of_node(unchecked: &Unchecked, node: Node) -> Option<Type> {
    let (holder, child, _) = climbed(node);
    of(unchecked, holder?, child)
}

/// What the function type of a lambda returns; nothing for a raw one, whose result javac erases.
fn returned(unchecked: &Unchecked, lambda: Node) -> Option<Type> {
    let target = of_node(unchecked, lambda)?;
    let raw =
        matches!(&target, Type::Class(name, arguments) if arguments.is_empty() && unchecked.lint.index.generic(name));
    if raw || unchecked.top_inherits_raw(&target) {
        return None;
    }
    unchecked.resolver.function_type(&target).map(|(_, returned)| returned)
}

/// The switch whose rule has this statement as its body.
pub fn switch_of(statement: Node<'_>) -> Option<Node<'_>> {
    let rule = parent(statement).filter(|rule| rule.kind() == "switch_rule")?;
    ancestor(rule, &["switch_expression"])
}

/// A switch used as a statement, which discards the values of its rules.
pub fn discards(switch: Node) -> bool {
    parent(switch).is_some_and(|holder| {
        matches!(
            holder.kind(),
            "block" | "constructor_body" | "switch_block_statement_group"
        )
    })
}
