//! `spreadCopyFix` (`fixes/collections/spread-copy-fix.mts`) and `fallbackSpreadFix` (`fallback-spread-fix.mts`):
//! a spread of an array that is already new, or whose receiver takes any iterable, is dropped, and so is the `|| {}`
//! fallback of an object spread whose value is always an object or falsy.
use super::{is_global_name, token_after};
use crate::typescript::rules::Context;
use crate::typescript::rules::repeated_runs::unwrapped;
use crate::typescript::rules::support::fixes::Edit;
use crate::typescript::rules::support::fixes::edits::{has_comment_in, text_of};
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;

const STATIC_RESULTS: &[(&str, &[&str])] = &[("Array", &["from", "of"]), ("Object", &["entries", "keys", "values"])];
const DENSE_METHODS: &[&str] = &["flat", "toReversed", "toSorted", "toSpliced", "with"];
const COPYING_METHODS: &[&str] = &["concat", "slice"];
const COLLECTIONS: &[&str] = &["Map", "Set", "WeakMap", "WeakSet"];
const ITERABLE_TAKERS: &[(&str, &[&str])] = &[("Array", &["from"]), ("Promise", &["all", "allSettled", "any", "race"])];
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

fn names(table: &[(&str, &[&str])], owner: &str, name: &str) -> bool {
    table
        .iter()
        .any(|(candidate, names)| *candidate == owner && names.contains(&name))
}

fn holds_only_arrays(scopes: &Scopes, node: Node) -> bool {
    scopes.ask(|types| types.holds_only_arrays(node.start(), node.end())) == Some(true)
}

fn items_may_be_holes(scopes: &Scopes, node: Node) -> bool {
    scopes.ask(|types| Some(types.items_may_be_holes(node.start(), node.end()))) != Some(false)
}

fn is_dense_argument(scopes: &Scopes, argument: Node) -> bool {
    if argument.is("SpreadElement") {
        return false;
    }
    if holds_only_arrays(scopes, argument) {
        return !items_may_be_holes(scopes, argument);
    }
    scopes.ask(|types| types.is_primitive_at(argument.start(), argument.end()))
}

/// `isFreshCall`: `Array.from`, `Array.of` and `Object.entries`, `keys` or `values` of the globals, or a method of
/// an array that gives back a new one without holes.
fn is_fresh_call(context: &Context, call: Node) -> bool {
    let Some((owner, name)) = plain_method(call) else {
        return false;
    };
    if names(STATIC_RESULTS, &owner, &name) {
        return is_global_name(context, call, &owner);
    }
    let dense = DENSE_METHODS.contains(&name.as_str());
    let receiver = call.node("callee").and_then(|callee| callee.node("object"));
    let (Some((_, scopes)), Some(receiver)) = (context.estree, receiver) else {
        return false;
    };
    if !(dense || COPYING_METHODS.contains(&name.as_str())) || !holds_only_arrays(scopes, receiver) {
        return false;
    }
    dense
        || (name != "concat"
            || call
                .nodes("arguments")
                .into_iter()
                .all(|argument| is_dense_argument(scopes, argument)))
            && !items_may_be_holes(scopes, receiver)
}

/// `takesIterable`: `new Set([...value])` and `Array.from([...value])` read any iterable themselves.
fn takes_iterable(context: &Context, array: Node, parent: Node) -> bool {
    let arguments = parent.list("arguments");
    if arguments.first() != Some(&Some(array)) {
        return false;
    }
    if parent.is("NewExpression") {
        let callee = parent.node("callee").filter(|callee| callee.is("Identifier"));
        return callee.is_some_and(|callee| {
            callee
                .name()
                .is_some_and(|name| COLLECTIONS.contains(&name.as_ref()) && is_global_name(context, callee, &name))
        });
    }
    parent.is("CallExpression")
        && arguments.len() == 1
        && plain_method(parent).is_some_and(|(owner, name)| {
            names(ITERABLE_TAKERS, &owner, &name) && is_global_name(context, parent, &owner)
        })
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

/// `spreadCopyFix`: `[...value]` becomes `value`, for a value that is a new dense array or that the receiver reads as
/// it is.
pub fn spread_copy_fix(context: &Context, array: Node, spread: Node) -> Option<Vec<Edit>> {
    let value = spread.node("argument")?;
    let parent = array.parent()?;
    let (_, scopes) = context.estree?;
    let new_target = parent.is("NewExpression") && parent.node("callee") == Some(array);
    if new_target
        || ASSERTIONS.contains(&parent.kind())
        || starts_from_sized_array(value)
        || has_comment_in(context, array.start(), array.end())
    {
        return None;
    }
    let read_as_it_is = || {
        takes_iterable(context, array, parent) && scopes.ask(|types| types.is_present_value(value.start(), value.end()))
    };
    let may_be_tuple = || scopes.ask(|types| types.may_be_tuple(value.start(), value.end()));
    if !(is_fresh_value(context, value) || read_as_it_is()) || may_be_tuple() {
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

/// `fallbackSpreadFix`: `...(value || {})` becomes `...value` in a JavaScript file, and where the type can be spread.
pub fn fallback_spread_fix(context: &Context, spread: Node, logical: Node) -> Option<Vec<Edit>> {
    let left = logical.node("left")?;
    let plain = spread.node("argument") == Some(logical)
        && !left.is("SequenceExpression")
        && !has_comment_in(context, spread.start(), spread.end());
    let script = SCRIPT_EXTENSIONS
        .iter()
        .any(|extension| context.file.path.to_string().ends_with(extension));
    let (_, scopes) = context.estree?;
    if !plain || !(script || scopes.ask(|types| types.can_spread_value(left.start(), left.end()))) {
        return None;
    }
    let first = token_after(context, spread.start() + 3)?;
    Some(vec![Edit::replace(first, spread.end(), text_of(context, left))])
}
