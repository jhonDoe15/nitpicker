//! `placed` (`fixes/edits/placement.mts`): a rewritten expression in parentheses where its place needs them.
use crate::typescript::rules::support::view::Node;

const STANDALONE: [&str; 9] = [
    "IfStatement",
    "WhileStatement",
    "DoWhileStatement",
    "ReturnStatement",
    "VariableDeclarator",
    "ArrowFunctionExpression",
    "ExpressionStatement",
    "LogicalExpression",
    "ConditionalExpression",
];

fn is_operand(node: Node, parent: Node) -> bool {
    if parent.is("CallExpression") || parent.is("NewExpression") {
        return parent.list("arguments").contains(&Some(node));
    }
    if parent.is("Property") {
        return parent.node("value") == Some(node)
            && parent.parent().is_some_and(|object| object.is("ObjectExpression"));
    }
    if parent.is("AssignmentExpression") {
        return parent.node("right") == Some(node);
    }
    parent.is("ArrayExpression") || parent.is("TemplateLiteral")
}

/// The text for the place of the node.
pub fn placed(node: Node, text: &str) -> String {
    let safe = node.parent().is_some_and(|parent| {
        STANDALONE.iter().any(|kind| parent.is(kind))
            || is_operand(node, parent)
            || (parent.is("UnaryExpression") && parent.text("operator").as_deref() == Some("!"))
    });
    if safe { text.to_string() } else { format!("({text})") }
}
