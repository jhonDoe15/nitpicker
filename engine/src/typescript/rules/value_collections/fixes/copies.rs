//! `spreadCopyFix` (`fixes/collections/spread-copy-fix.mts`) and `fallbackSpreadFix` (`fallback-spread-fix.mts`)
//! without types: a spread of an array that is already new is dropped, and in a JavaScript file the `|| {}` fallback of
//! an object spread is dropped.
use super::{is_global_name, token_after};
use crate::typescript::rules::Context;
use crate::typescript::rules::repeated_runs::unwrapped;
use crate::typescript::rules::support::fixes::Edit;
use crate::typescript::rules::support::fixes::edits::{has_comment_in, text_of};
use crate::typescript::rules::support::view::Node;

const STATIC_RESULTS: &[(&str, &[&str])] = &[("Array", &["from", "of"]), ("Object", &["entries", "keys", "values"])];
const BARE_PARENTS: &[&str] = &[
    "ReturnStatement",
    "ExpressionStatement",
    "ArrayExpression",
    "SpreadElement",
    "AwaitExpression",
];
const ASSERTIONS: &[&str] = &["TSAsExpression", "TSTypeAssertion", "TSSatisfiesExpression"];
const SCRIPT_EXTENSIONS: &[&str] = &[".js", ".cjs", ".mjs", ".jsx"];

/// `plainMethod`: the owner's name (empty unless a plain name) and the method of `owner.method(...)`.
pub fn plain_method(call: Node) -> Option<(String, String)> {
    let callee = call.node("callee").filter(|callee| callee.is("MemberExpression"))?;
    if callee.flag("computed") || callee.flag("optional") || call.flag("optional") {
        return None;
    }
    let property = callee
        .node("property")
        .filter(|property| property.is("Identifier"))?
        .name()?
        .into_owned();
    let object = callee.node("object")?;
    let owner = if object.is("Identifier") {
        object.name()?.into_owned()
    } else {
        String::new()
    };
    Some((owner, property))
}

fn is_sized_start(node: Node) -> bool {
    if !node.is("NewExpression") && !node.is("CallExpression") {
        return false;
    }
    let arguments = node.list("arguments");
    node.node("callee")
        .is_some_and(|callee| callee.is("Identifier") && callee.name().as_deref() == Some("Array"))
        && arguments.len() == 1
        && !arguments[0].is_some_and(|argument| argument.is("SpreadElement"))
}

fn next_receiver(current: Node) -> Option<Node> {
    if current.is("MemberExpression") {
        return current.node("object").map(unwrapped);
    }
    if !current.is("CallExpression") {
        return None;
    }
    let callee = unwrapped(current.node("callee")?);
    if callee.is("MemberExpression") {
        callee.node("object").map(unwrapped)
    } else {
        None
    }
}

/// `startsFromSizedArray`: the receiver chain starts at `Array(n)` or `new Array(n)`.
pub fn starts_from_sized_array(node: Node) -> bool {
    let mut current = Some(unwrapped(node));
    while let Some(node) = current {
        if is_sized_start(node) {
            return true;
        }
        current = next_receiver(node);
    }
    false
}

/// `isFreshCall` without types: `Array.from`, `Array.of` and `Object.entries`, `keys` or `values` of the globals.
fn is_fresh_call(context: &Context, call: Node) -> bool {
    let Some((owner, name)) = plain_method(call) else {
        return false;
    };
    STATIC_RESULTS
        .iter()
        .any(|(candidate, names)| *candidate == owner && names.contains(&name.as_str()))
        && is_global_name(context, call, &owner)
}

fn is_fresh_value(context: &Context, value: Node) -> bool {
    if value.is("ArrayExpression") {
        return value.list("elements").iter().all(Option::is_some);
    }
    if value.is("AwaitExpression") {
        let Some(argument) = value.node("argument").filter(|argument| argument.is("CallExpression")) else {
            return false;
        };
        return plain_method(argument)
            .is_some_and(|(owner, name)| owner == "Promise" && matches!(name.as_str(), "all" | "allSettled"))
            && is_global_name(context, argument, "Promise");
    }
    value.is("CallExpression") && is_fresh_call(context, value)
}

fn is_bare_slot(array: Node) -> bool {
    let Some(parent) = array.parent() else { return false };
    let slot = match parent.kind() {
        "CallExpression" | "NewExpression" => return parent.list("arguments").contains(&Some(array)),
        "VariableDeclarator" => "init",
        "AssignmentExpression" => "right",
        "Property" => "value",
        "ArrowFunctionExpression" => "body",
        kind => return BARE_PARENTS.contains(&kind),
    };
    parent.node(slot) == Some(array)
}

/// `spreadCopyFix`: `[...value]` becomes `value`, for a value that is a new dense array.
pub fn spread_copy_fix(context: &Context, array: Node, spread: Node) -> Option<Vec<Edit>> {
    let value = spread.node("argument")?;
    let parent = array.parent()?;
    let new_target = parent.is("NewExpression") && parent.node("callee") == Some(array);
    if new_target
        || ASSERTIONS.contains(&parent.kind())
        || starts_from_sized_array(value)
        || has_comment_in(context, array.start(), array.end())
        || !is_fresh_value(context, value)
    {
        return None;
    }
    let text = text_of(context, value);
    let text = if value.is("AwaitExpression") && !is_bare_slot(array) {
        format!("({text})")
    } else {
        text.to_string()
    };
    Some(vec![Edit::replace(array.start(), array.end(), text)])
}

/// `fallbackSpreadFix` without types: only in a JavaScript file, `...(value || {})` becomes `...value`.
pub fn fallback_spread_fix(context: &Context, spread: Node, logical: Node) -> Option<Vec<Edit>> {
    let left = logical.node("left")?;
    let plain = spread.node("argument") == Some(logical)
        && !left.is("SequenceExpression")
        && !has_comment_in(context, spread.start(), spread.end());
    let script = SCRIPT_EXTENSIONS
        .iter()
        .any(|extension| context.file.path.to_string().ends_with(extension));
    if !plain || !script {
        return None;
    }
    let first = token_after(context, spread.start() + 3)?;
    Some(vec![Edit::replace(first, spread.end(), text_of(context, left))])
}
