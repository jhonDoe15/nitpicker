//! NP_SYNC_AND_NULL_CHECK_FIELD, measured: `synchronized (F) { ... }` on a `static` field `F` (a name or `Class.F`)
//! whose block starts by comparing `F` with `null`, as the first thing it evaluates: an `if` or `while` condition, a
//! `return`, an expression statement or a local variable's value, also behind `!`, `&&`, `||`, a ternary condition
//! and braces. An instance field, a local copy, a comparison written `null == F`, another field, any call or
//! statement before the check, or a lambda do not count. The line is the one of the checking statement.
use super::super::{Context, names, place};
use crate::engine::source::named_children;
use crate::java::types::expr::{Binding, Receiver, unwrap};
use crate::java::types::model::flag;
use tree_sitter::Node;

pub const PATTERN: &str = "NP_SYNC_AND_NULL_CHECK_FIELD";

/// The class that declares the `static` field an expression names, and the field's name.
fn static_field(context: &Context, expression: Node) -> Option<(String, String)> {
    let expression = unwrap(expression);
    match expression.kind() {
        "identifier" => match context.resolver.binding(expression, context.text(expression))? {
            Binding::Field(_, info, field) if field.flags & flag::STATIC != 0 => {
                Some((info.name.clone(), field.name.clone()))
            }
            _ => None,
        },
        "field_access" => {
            let name = context.text(expression.child_by_field_name("field")?);
            match context.resolver.receiver(expression.child_by_field_name("object")?)? {
                Receiver::Static(owner) => context
                    .resolver
                    .index
                    .field(&owner, name)
                    .filter(|(_, field)| field.flags & flag::STATIC != 0)
                    .map(|(info, field)| (info.name.clone(), field.name.clone())),
                Receiver::Value(_) => None,
            }
        }
        _ => None,
    }
}

/// The `F == null` or `F != null` an expression evaluates before anything else.
fn leading(expression: Node<'_>) -> Option<Node<'_>> {
    let expression = unwrap(expression);
    match expression.kind() {
        "binary_expression" => {
            let operator = expression.child_by_field_name("operator")?.kind();
            let right = unwrap(expression.child_by_field_name("right")?);
            match operator {
                "==" | "!=" if right.kind() == "null_literal" => Some(expression),
                "&&" | "||" => leading(expression.child_by_field_name("left")?),
                _ => None,
            }
        }
        "unary_expression" if expression.child_by_field_name("operator")?.kind() == "!" => {
            leading(expression.child_by_field_name("operand")?)
        }
        "ternary_expression" => leading(expression.child_by_field_name("condition")?),
        _ => None,
    }
}

/// The statement that runs first in a block, and the expression it evaluates first.
fn first(block: Node<'_>) -> Option<(Node<'_>, Node<'_>)> {
    let statement = named_children(block)
        .into_iter()
        .find(|part| !part.kind().ends_with("comment"))?;
    let expression = match statement.kind() {
        "block" => return first(statement),
        "if_statement" | "while_statement" => statement.child_by_field_name("condition")?,
        "for_statement" if statement.child_by_field_name("init").is_none() => {
            statement.child_by_field_name("condition")?
        }
        "return_statement" | "expression_statement" => named_children(statement)
            .into_iter()
            .find(|part| !part.kind().ends_with("comment"))?,
        "local_variable_declaration" => {
            let declarator = named_children(statement)
                .into_iter()
                .find(|part| part.kind() == "variable_declarator")?;
            declarator.child_by_field_name("value")?
        }
        _ => return None,
    };
    Some((statement, expression))
}

pub fn check<'a>(context: &Context<'a>, nodes: &[Node<'a>], label: &str) {
    for block in nodes
        .iter()
        .copied()
        .filter(|node| node.kind() == "synchronized_statement")
    {
        let Some(locked) = block.named_child(0).and_then(|lock| static_field(context, lock)) else {
            continue;
        };
        let Some((statement, expression)) = block.child_by_field_name("body").and_then(first) else {
            continue;
        };
        let Some(comparison) = leading(expression) else {
            continue;
        };
        if comparison
            .child_by_field_name("left")
            .and_then(|left| static_field(context, left))
            != Some(locked.clone())
        {
            continue;
        }
        let owner = names::binary(context, &locked.0);
        let field = format!("{}.{}", names::short(&owner), locked.1);
        let message = format!("In {label} the field {field} is synchronized on and then checked if null.");
        context.report_listed(
            PATTERN,
            statement,
            context.line(statement),
            message,
            place::function(label),
            2,
            vec![label.to_string(), field],
        );
    }
}
