//! `restoreHookFix`: an `afterEach` that restores what a suite-level call changed, added after the call's statement.
use crate::typescript::rules::Context;
use crate::typescript::rules::support::fixes::Edit;
use crate::typescript::rules::support::fixes::edits::is_declared;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use std::borrow::Cow;

fn restore_of(method: &str) -> Option<&'static str> {
    match method {
        "useFakeTimers" => Some("useRealTimers"),
        "stubGlobal" => Some("unstubAllGlobals"),
        "stubEnv" => Some("unstubAllEnvs"),
        _ => None,
    }
}

fn is_function(node: Node) -> bool {
    matches!(node.kind(), "ArrowFunctionExpression" | "FunctionExpression")
}

fn root_name(callee: Node) -> Option<String> {
    let mut root = callee;
    while root.is("MemberExpression") {
        root = root.node("object")?;
    }
    root.is("Identifier")
        .then(|| root.name().map(Cow::into_owned))
        .flatten()
}

fn is_describe_body(block: Node) -> bool {
    let Some(owner) = block.parent() else { return false };
    let Some(call) = owner.parent().filter(|call| call.is("CallExpression")) else {
        return false;
    };
    is_function(owner)
        && call.nodes("arguments").contains(&owner)
        && call.node("callee").and_then(root_name).as_deref() == Some("describe")
}

fn is_suite_level(parent: Node) -> bool {
    parent.is("Program") || (parent.is("BlockStatement") && is_describe_body(parent))
}

fn suite_statement(call: Node) -> Option<Node> {
    std::iter::once(call)
        .chain(call.ancestors())
        .find(|node| node.is("ExpressionStatement") && node.parent().is_some_and(is_suite_level))
}

pub fn restore_hook_fix(context: &Context, scopes: &Scopes, call: Node, method: &str) -> Option<Edit> {
    let subject = call
        .node("callee")
        .filter(|callee| callee.is("MemberExpression"))?
        .node("object");
    let subject = subject.filter(|subject| subject.is("Identifier"))?;
    let anchor = suite_statement(call)?;
    let restore = restore_of(method)?;
    let name = subject.name()?;
    if !(is_declared(scopes, call, "afterEach") || !is_declared(scopes, call, &name)) {
        return None;
    }
    let column = context.file.lines.column_utf16(context.file.text, anchor.start()) as usize;
    let pad = " ".repeat(column);
    let hook = format!("afterEach(() => {{\n{pad}  {name}.{restore}();\n{pad}}});");
    Some(Edit::insert(anchor.end(), format!("\n\n{pad}{hook}")))
}
