//! `uselessSpread` and `fallbackSpread` of `spreads.mts`.
use crate::typescript::rules::Context;
use crate::typescript::rules::repeated_runs::{called_member, member_name, unwrapped};
use crate::typescript::rules::support::fixes::Fixes;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::value_collections::fixes::copies::{fallback_spread_fix, spread_copy_fix};
use crate::typescript::rules::value_collections::fixes::fixing;

const ARRAY_RESULTS: &[(&str, &[&str])] = &[("Array", &["from", "of"]), ("Object", &["entries", "keys", "values"])];
const PROMISE_ARRAYS: &[(&str, &[&str])] = &[("Promise", &["all", "allSettled"])];
const ARRAY_COPIES: &[&str] = &["concat", "flat", "slice", "toReversed", "toSorted", "toSpliced", "with"];
const ITERABLE_ARGUMENT: &[(&str, &[&str])] =
    &[("Array", &["from"]), ("Promise", &["all", "allSettled", "any", "race"])];
const ITERABLE_CONSTRUCTORS: &[&str] = &["Map", "Set", "WeakMap", "WeakSet"];

fn static_call(node: Node, owners: &[(&str, &[&str])]) -> bool {
    let call = unwrapped(node);
    let Some(member) = call.is("CallExpression").then(|| called_member(call)).flatten() else {
        return false;
    };
    let Some(owner) = member
        .node("object")
        .map(unwrapped)
        .filter(|owner| owner.is("Identifier"))
    else {
        return false;
    };
    let (Some(owner), Some(name)) = (owner.name(), member_name(member)) else {
        return false;
    };
    owners
        .iter()
        .any(|(candidate, names)| *candidate == owner && names.contains(&name.as_str()))
}

/// A method that returns a new array: `split` on any text, the others where the value is known to be an array.
fn is_array_method_result(scopes: &Scopes, member: Node) -> bool {
    let Some(name) = member_name(member).filter(|_| !member.flag("computed")) else {
        return false;
    };
    let on_array =
        |object: Node| scopes.ask(|types| types.holds_only_arrays(object.start(), object.end())) == Some(true);
    name == "split" || (ARRAY_COPIES.contains(&name.as_str()) && member.node("object").is_some_and(on_array))
}

fn is_new_array(scopes: &Scopes, node: Node) -> bool {
    let value = unwrapped(node);
    if value.is("ArrayExpression") {
        return true;
    }
    if value.is("AwaitExpression") {
        return value
            .node("argument")
            .is_some_and(|argument| static_call(argument, PROMISE_ARRAYS));
    }
    let member = value.is("CallExpression").then(|| called_member(value)).flatten();
    static_call(value, ARRAY_RESULTS) || member.is_some_and(|member| is_array_method_result(scopes, member))
}

fn takes_iterable(array: Node) -> bool {
    let Some(parent) = array.parent() else { return false };
    let arguments = parent.nodes("arguments");
    if parent.is("NewExpression") {
        let callee = parent.node("callee").map(unwrapped);
        return arguments.first() == Some(&array)
            && callee.is_some_and(|callee| {
                callee.is("Identifier")
                    && callee
                        .name()
                        .is_some_and(|name| ITERABLE_CONSTRUCTORS.contains(&name.as_ref()))
            });
    }
    parent.is("CallExpression")
        && arguments.len() == 1
        && arguments[0] == array
        && static_call(parent, ITERABLE_ARGUMENT)
}

pub fn useless_spread<'v>(context: &Context, array: Node<'v>) -> Option<(Node<'v>, String, Fixes)> {
    let elements = array.list("elements");
    let [Some(only)] = elements.as_slice() else { return None };
    if !only.is("SpreadElement") {
        return None;
    }
    let (_, scopes) = context.estree?;
    let what = if is_new_array(scopes, only.node("argument")?) {
        "an array that is already new"
    } else if takes_iterable(array) {
        "an iterable that the receiver already takes"
    } else {
        return None;
    };
    let fixes = fixing(spread_copy_fix(context, array, *only));
    Some((
        *only,
        format!("This spread copies {what} into a new array. Drop the spread and use the value itself."),
        fixes,
    ))
}

pub fn fallback_spread<'v>(context: &Context, spread: Node<'v>) -> Option<(Node<'v>, String, Fixes)> {
    let value = unwrapped(spread.node("argument")?);
    if !value.is("LogicalExpression") {
        return None;
    }
    let operator = value.text("operator")?;
    let fallback = unwrapped(value.node("right")?);
    let empty = fallback.is("ObjectExpression") && fallback.list("properties").is_empty();
    if !matches!(operator.as_ref(), "||" | "??") || !empty {
        return None;
    }
    let message = format!(
        "Spreading `undefined` or `null` adds nothing, so the `{operator} {{}}` fallback is not needed: spread the value itself."
    );
    Some((spread, message, fixing(fallback_spread_fix(context, spread, value))))
}
