//! Whether every use of a parameter only reads it into a condition.
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::Node;
use oxc_semantic::SymbolId;

fn is_boolean_literal(node: Node) -> bool {
    node.is("Literal")
        && matches!(
            node.get("value"),
            crate::typescript::rules::support::view::Value::Bool(_)
        )
}

fn is_carried(parent: Option<Node>) -> bool {
    let Some(parent) = parent else { return false };
    match parent.kind() {
        "TSNonNullExpression"
        | "TSAsExpression"
        | "TSSatisfiesExpression"
        | "ChainExpression"
        | "LogicalExpression" => true,
        "UnaryExpression" => parent.text("operator").as_deref() == Some("!"),
        "BinaryExpression" => {
            matches!(parent.text("operator").as_deref(), Some("===" | "!==" | "==" | "!="))
                && [parent.node("left"), parent.node("right")]
                    .into_iter()
                    .flatten()
                    .any(is_boolean_literal)
        }
        _ => false,
    }
}

fn is_test_of(parent: Option<Node>, node: Node) -> bool {
    let Some(parent) = parent else { return false };
    match parent.kind() {
        "SwitchStatement" => parent.node("discriminant") == Some(node),
        "IfStatement" | "ConditionalExpression" | "WhileStatement" | "DoWhileStatement" | "ForStatement" => {
            parent.node("test") == Some(node)
        }
        _ => false,
    }
}

fn is_guarded_statement(parent: Option<Node>, node: Node, identifier: Node) -> bool {
    parent.is_some_and(|parent| parent.is("ExpressionStatement"))
        && node.is("LogicalExpression")
        && node.text("operator").as_deref() != Some("??")
        && node
            .node("right")
            .is_some_and(|right| identifier.start() < right.start())
}

fn condition_root(identifier: Node) -> bool {
    let node = std::iter::once(identifier)
        .chain(identifier.ancestors())
        .find(|each| !is_carried(each.parent()));
    node.is_some_and(|node| is_test_of(node.parent(), node) || is_guarded_statement(node.parent(), node, identifier))
}

pub fn is_flag(scopes: &Scopes, symbol: SymbolId) -> bool {
    let declared: Vec<u32> = scopes
        .defs(symbol)
        .iter()
        .filter(|definition| definition.kind == DefKind::Variable)
        .map(|definition| definition.name.start())
        .collect();
    let uses: Vec<_> = scopes
        .references(symbol)
        .into_iter()
        .filter(|reference| !(reference.write && declared.contains(&reference.identifier.start())))
        .collect();
    uses.iter().all(|reference| !reference.write) && uses.iter().any(|reference| condition_root(reference.identifier))
}
