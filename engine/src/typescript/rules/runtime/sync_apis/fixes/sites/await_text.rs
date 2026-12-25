//! `awaiting` (`await-text.mts`): `await` before an expression, in parentheses where the code around it needs them.
use crate::typescript::rules::Context;
use crate::typescript::rules::support::fixes::edits::token_char_before;
use crate::typescript::rules::support::view::Node;

const BARE_PARENTS: &[&str] = &[
    "ExpressionStatement",
    "ReturnStatement",
    "ThrowStatement",
    "VariableDeclarator",
    "AssignmentExpression",
    "AssignmentPattern",
    "ArrayExpression",
    "SpreadElement",
    "TemplateLiteral",
    "IfStatement",
    "WhileStatement",
    "DoWhileStatement",
    "SwitchStatement",
    "SwitchCase",
    "ConditionalExpression",
    "LogicalExpression",
    "ForStatement",
    "ForOfStatement",
    "ForInStatement",
    "ArrowFunctionExpression",
    "SequenceExpression",
    "YieldExpression",
];

fn is_bare(call: Node, parent: Node) -> bool {
    match parent.kind() {
        "CallExpression" | "NewExpression" => parent.nodes("arguments").contains(&call),
        "Property" => parent.node("value") == Some(call),
        "BinaryExpression" => parent.text("operator").as_deref() != Some("**") || parent.node("left") != Some(call),
        kind => BARE_PARENTS.contains(&kind),
    }
}

/// The expression statement whose first token is the first of the call.
fn statement_starting_with(call: Node) -> Option<Node> {
    std::iter::once(call)
        .chain(call.ancestors())
        .take_while(|node| node.start() == call.start())
        .find(|node| node.is("ExpressionStatement"))
}

/// Whether the `}` at the offset closes a block that is a statement or the body of a declaration.
fn closes_statement_block(program: Node, offset: u32) -> bool {
    let mut innermost = program;
    while let Some(inner) = innermost
        .children()
        .into_iter()
        .find(|child| child.start() <= offset && offset < child.end())
    {
        innermost = inner;
    }
    innermost.is("BlockStatement")
        && innermost
            .parent()
            .is_some_and(|owner| !owner.is("FunctionExpression") && !owner.is("ArrowFunctionExpression"))
}

/// A statement that starts with `(` after one without a `;` would be read as a call of it.
fn ends_statement(context: &Context, statement: Node) -> bool {
    match token_char_before(context, statement.start()) {
        None | Some((_, ';' | '{')) => true,
        Some((at, '}')) => closes_statement_block(statement.view.program(), at),
        Some(_) => false,
    }
}

pub fn awaiting(context: &Context, call: Node, expression: &str) -> Option<String> {
    let parent = call.parent()?;
    if parent.is("AwaitExpression") {
        return Some(expression.to_string());
    }
    if is_bare(call, parent) {
        return Some(format!("await {expression}"));
    }
    statement_starting_with(call)
        .is_none_or(|statement| ends_statement(context, statement))
        .then(|| format!("(await {expression})"))
}
