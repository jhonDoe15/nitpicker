//! `listed-entries.mts`: the entry name of a loop or callback over a directory listing of names.
use crate::typescript::rules::repeated_runs::invariance::innermost_repeat;
use crate::typescript::rules::repeated_runs::{called_member, member_name};
use crate::typescript::rules::repeated_work::calls::is_fs_call;
use crate::typescript::rules::repeated_work::{first_def, is_const_declarator, plain};
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use std::borrow::Cow;

const LISTINGS: &[&str] = &["readdir", "readdirSync"];
const ENTRY_METHODS: &[&str] = &["filter", "flatMap", "forEach", "map", "some", "every", "find"];

/// `calledName`: the name of a callee or of the member it calls.
pub fn called_name(callee: Node) -> Option<String> {
    if callee.is("Identifier") {
        callee.name().map(Cow::into_owned)
    } else {
        member_name(callee)
    }
}

fn is_name_listing(scopes: &Scopes, node: Node) -> bool {
    let value = plain(node);
    let call = if value.is("AwaitExpression") {
        value.node("argument").map(plain)
    } else {
        Some(value)
    };
    let Some(call) = call.filter(|call| call.is("CallExpression")) else {
        return false;
    };
    let arguments = call.list("arguments");
    let Some(callee) = call.node("callee") else {
        return false;
    };
    arguments.len() <= 2
        && LISTINGS.contains(&called_name(callee).unwrap_or_default().as_str())
        && is_fs_call(scopes, callee)
        && arguments
            .get(1)
            .is_none_or(|options| options.is_some_and(|options| options.is("Literal")))
}

fn is_listing(scopes: &Scopes, node: Node) -> bool {
    let value = plain(node);
    if !value.is("Identifier") {
        return is_name_listing(scopes, value);
    }
    let declarator = first_def(scopes, value)
        .map(|definition| definition.node)
        .filter(|declarator| is_const_declarator(*declarator));
    declarator
        .and_then(|declarator| declarator.node("init"))
        .is_some_and(|init| is_name_listing(scopes, init))
}

fn lists_entries(scopes: &Scopes, call: Node) -> bool {
    let Some(member) = called_member(call) else {
        return false;
    };
    ENTRY_METHODS.contains(&member_name(member).unwrap_or_default().as_str())
        && member.node("object").is_some_and(|object| is_listing(scopes, object))
}

fn callback_entry<'s>(scopes: &Scopes<'_, 's>, function: Node<'s>) -> Option<Node<'s>> {
    let call = function.parent().filter(|call| call.is("CallExpression"))?;
    if call.list("arguments").first().copied().flatten() != Some(function) {
        return None;
    }
    let entry = function.list("params").first().copied().flatten();
    entry.filter(|entry| lists_entries(scopes, call) && entry.is("Identifier"))
}

fn loop_entry<'s>(scopes: &Scopes<'_, 's>, lp: Node<'s>) -> Option<Node<'s>> {
    if !lp.is("ForOfStatement") || !lp.node("right").is_some_and(|right| is_listing(scopes, right)) {
        return None;
    }
    let left = lp.node("left").filter(|left| left.is("VariableDeclaration"))?;
    left.nodes("declarations")
        .into_iter()
        .next()?
        .node("id")
        .filter(|id| id.is("Identifier"))
}

/// `listedEntry`: the entry of the listing the node is handled for.
pub fn listed_entry<'s>(scopes: &Scopes<'_, 's>, node: Node<'s>) -> Option<Node<'s>> {
    let repeat = innermost_repeat(node)?;
    if repeat.node.is("ArrowFunctionExpression") || repeat.node.is("FunctionExpression") {
        callback_entry(scopes, repeat.node)
    } else {
        loop_entry(scopes, repeat.node)
    }
}
