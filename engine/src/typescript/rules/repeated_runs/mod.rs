//! What the rules about work repeated per item share: `repeated-runs.mts` of the ESLint plugin (member chains, the
//! role of a callback, a walk over the code under a node) and the loop invariance of `loop-invariance.mts`.
pub mod copy_forms;
pub mod group_spread;
pub mod invariance;
mod keyed_loop;
pub mod loop_copy;

use crate::typescript::rules::security_values::is_function_node;
use crate::typescript::rules::support::nodes::unwrap;
use crate::typescript::rules::support::view::{Node, Value};

const WRAPPERS: &[&str] = &[
    "ChainExpression",
    "TSAsExpression",
    "TSSatisfiesExpression",
    "TSNonNullExpression",
    "TSTypeAssertion",
];
const ITERATION_METHODS: &[&str] = &[
    "every",
    "filter",
    "find",
    "findIndex",
    "findLast",
    "findLastIndex",
    "flatMap",
    "forEach",
    "map",
    "reduce",
    "reduceRight",
    "some",
    "sort",
    "toSorted",
];
/// What holds one value at most: its `map` and `flatMap` run their function once.
const SINGLE_VALUES: &[&str] = &["Effect", "Either", "Exit", "Layer", "Option", "Result", "TaskEither"];
const LISTENER_METHODS: &[&str] = &[
    "addEventListener",
    "addListener",
    "on",
    "once",
    "prependListener",
    "prependOnceListener",
    "subscribe",
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Role {
    Callback,
    Handler,
}

/// `unwrapped`: the expression under type assertions and optional chains.
pub fn unwrapped(node: Node) -> Node {
    unwrap(node, WRAPPERS)
}

/// `outerOf`: the outermost of the wrappers around a node.
pub fn outer_of(node: Node) -> Node {
    let mut current = node;
    while let Some(parent) = current.parent().filter(|parent| WRAPPERS.contains(&parent.kind())) {
        current = parent;
    }
    current
}

/// `memberName`: a plain property name, or the string of a computed one.
pub fn member_name(node: Node) -> Option<String> {
    if !node.is("MemberExpression") {
        return None;
    }
    let property = node.node("property")?;
    if !node.flag("computed") {
        return property
            .is("Identifier")
            .then(|| property.name().map(|name| name.into_owned()))
            .flatten();
    }
    match property.get("value") {
        Value::Text(..) if property.is("Literal") => property.text("value").map(|text| text.into_owned()),
        _ => None,
    }
}

/// `memberChain`: the value, then the objects of the member reads under it.
pub fn member_chain(node: Node) -> Vec<Node> {
    let mut chain = vec![unwrapped(node)];
    while let Some(object) = chain
        .last()
        .filter(|last| last.is("MemberExpression"))
        .and_then(|last| last.node("object"))
    {
        chain.push(unwrapped(object));
    }
    chain
}

/// `calledMember`.
pub fn called_member(call: Node) -> Option<Node> {
    let callee = unwrapped(call.node("callee")?);
    callee.is("MemberExpression").then_some(callee)
}

/// `mapsOneValue`: `Effect.map(..)` and the like.
fn maps_one_value(member: Node, method: &str) -> bool {
    let object = member
        .node("object")
        .filter(|object| object.is("Identifier"))
        .and_then(|object| object.name());
    matches!(method, "flatMap" | "map") && object.is_some_and(|name| SINGLE_VALUES.contains(&name.as_ref()))
}

/// `runsOnOneValue`: a function that such a step runs in place.
pub fn runs_on_one_value(function: Node) -> bool {
    let member = outer_of(function)
        .parent()
        .filter(|call| call.is("CallExpression"))
        .and_then(called_member);
    member.is_some_and(|member| member_name(member).is_some_and(|name| maps_one_value(member, &name)))
}

/// `callbackRole`, without the recursion role.
pub fn callback_role(function: Node) -> Option<Role> {
    let outer = outer_of(function);
    let call = outer.parent().filter(|call| call.is("CallExpression"))?;
    if !call.nodes("arguments").contains(&outer) {
        return None;
    }
    let member = called_member(call)?;
    let name = member_name(member).filter(|name| !maps_one_value(member, name))?;
    if ITERATION_METHODS.contains(&name.as_str()) {
        return Some(Role::Callback);
    }
    LISTENER_METHODS.contains(&name.as_str()).then_some(Role::Handler)
}

fn is_name_slot(node: Node, child: Node) -> bool {
    let plain = !node.flag("computed");
    (plain && node.is("MemberExpression") && node.node("property") == Some(child))
        || (plain && node.is("Property") && node.node("key") == Some(child) && node.node("value") != Some(child))
}

/// `someNode`: whether the node or any code under it, names of plain members and keys left out, matches.
pub fn some_node(node: Node, predicate: &mut dyn FnMut(Node) -> bool) -> bool {
    let mut pending = vec![node];
    while let Some(current) = pending.pop() {
        if predicate(current) {
            return true;
        }
        pending.extend(
            current
                .children()
                .into_iter()
                .filter(|child| !is_name_slot(current, *child)),
        );
    }
    false
}

/// `isFunction`.
pub fn is_function(node: Node) -> bool {
    is_function_node(node)
}
