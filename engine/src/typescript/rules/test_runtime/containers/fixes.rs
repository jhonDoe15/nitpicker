//! `teardownFix` and `pauseFix`: the calls rewritten to the fixture helpers, when the file declares them.
use crate::typescript::rules::Context;
use crate::typescript::rules::support::fixes::Edit;
use crate::typescript::rules::support::fixes::edits::{has_comment_in, is_declared, text_of};
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;

const DECLARATIONS: [&str; 3] = ["VariableDeclaration", "FunctionDeclaration", "ClassDeclaration"];
const ESCAPES: [&str; 4] = [
    "ReturnStatement",
    "BreakStatement",
    "ContinueStatement",
    "YieldExpression",
];

/// `teardownFix`: `x.stop()` as `teardownContainer(x)`.
pub fn teardown_fix(context: &Context, scopes: &Scopes, call: Node, member: Node) -> Option<Edit> {
    let callee = call.node("callee")?;
    let optional = call.flag("optional")
        || member.flag("optional")
        || call.parent().is_some_and(|parent| parent.is("ChainExpression"));
    if !call.list("arguments").is_empty() || optional || callee.is("ChainExpression") {
        return None;
    }
    if !is_declared(scopes, call, "teardownContainer") || has_comment_in(context, call.start(), call.end()) {
        return None;
    }
    let object = member.node("object")?;
    Some(Edit::replace(
        call.start(),
        call.end(),
        format!("teardownContainer({})", text_of(context, object)),
    ))
}

/// `unpausedSubject`: the receiver of an `await x.unpause();` statement.
fn unpaused_subject<'a>(context: &Context<'a, '_>, statement: Node) -> Option<&'a str> {
    let awaited = statement
        .node("expression")
        .filter(|expression| statement.is("ExpressionStatement") && expression.is("AwaitExpression"))?;
    let call = awaited
        .node("argument")
        .filter(|argument| argument.is("CallExpression"))?;
    let callee = call
        .node("callee")
        .filter(|callee| callee.is("MemberExpression") && !callee.flag("computed"))?;
    let unpause = callee.node("property").and_then(|property| property.name()).as_deref() == Some("unpause");
    (unpause && call.list("arguments").is_empty())
        .then(|| callee.node("object").map(|object| text_of(context, object)))
        .flatten()
}

/// `containsNode` with `intoFunctions: false`: a match in the node or below it, not looking into nested functions.
fn contains_match(root: Node, matches: &dyn Fn(Node) -> bool) -> bool {
    let mut pending = vec![root];
    while let Some(node) = pending.pop() {
        if matches(node) {
            return true;
        }
        if node.kind().contains("Function") && node != root {
            continue;
        }
        pending.extend(node.children());
    }
    false
}

fn moves_out(statement: Node) -> bool {
    DECLARATIONS.contains(&statement.kind())
        || contains_match(statement, &|node| {
            ESCAPES.contains(&node.kind()) || (node.is("Identifier") && node.name().as_deref() == Some("arguments"))
        })
}

/// `pausedWork`: the statements between an awaited `x.pause()` and the `await x.unpause()` after it, and the range
/// from the one to the other.
fn paused_work<'v>(context: &Context, call: Node<'v>) -> Option<(String, Vec<Node<'v>>, (u32, u32))> {
    let awaited = call.parent().filter(|parent| parent.is("AwaitExpression"))?;
    let statement = awaited
        .parent()
        .filter(|statement| statement.is("ExpressionStatement"))?;
    let block = statement
        .parent()
        .filter(|block| block.is("BlockStatement") || block.is("Program"))?;
    let callee = call.node("callee").filter(|callee| callee.is("MemberExpression"))?;
    let subject = text_of(context, callee.node("object")?);
    let body = block.nodes("body");
    let index = body.iter().position(|item| *item == statement)?;
    let last = body
        .iter()
        .enumerate()
        .skip(index + 1)
        .find(|(_, candidate)| unpaused_subject(context, **candidate) == Some(subject))
        .map(|(at, _)| at)?;
    let between = body[index + 1..last].to_vec();
    let movable = !between.is_empty() && !between.iter().any(|item| moves_out(*item));
    movable.then(|| (subject.to_string(), between, (statement.start(), body[last].end())))
}

fn work_text(context: &Context, between: &[Node]) -> String {
    let text = context.file.text;
    let start = between.first().map_or(0, |first| first.start() as usize);
    let line_start = text.as_bytes()[..start]
        .iter()
        .rposition(|byte| *byte == b'\n')
        .map_or(0, |at| at + 1);
    let indented = text[line_start..start]
        .chars()
        .all(|character| character == ' ' || character == '\t');
    let end = between.last().map_or(text.len(), |last| last.end() as usize);
    text[if indented { line_start } else { start }..end].to_string()
}

/// `pauseFix`: the paused work moved into `await withPausedContainer(x, async () => { ... });`.
pub fn pause_fix(context: &Context, scopes: &Scopes, call: Node) -> Option<Edit> {
    let (subject, between, (start, end)) = paused_work(context, call)?;
    if !is_declared(scopes, call, "withPausedContainer") || has_comment_in(context, start, end) {
        return None;
    }
    let work = work_text(context, &between);
    Some(Edit::replace(
        start,
        end,
        format!("await withPausedContainer({subject}, async () => {{\n{work}\n}});"),
    ))
}
