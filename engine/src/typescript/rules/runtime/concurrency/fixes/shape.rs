//! `mapShape` (`map-shape.mts`) and `isStableReceiver` (`stable-receiver.mts`): `combinator(list.map(callback))`, and
//! what makes the list and the callback the same when the calls start later.
use crate::typescript::rules::fan_out::resolve::{Env, unwrapped};
use crate::typescript::rules::patterns::syntax::string_value;
use crate::typescript::rules::support::nodes::{holds, is_function, is_identifier, name_of};
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::value_collections::costly_forms::lookup::receivers::MUTATORS;

const FRESH: &[&str] = &["ArrayExpression", "CallExpression", "NewExpression"];

pub struct MapShape<'v> {
    pub receiver: Node<'v>,
    pub callback: Node<'v>,
}

pub fn map_shape(call: Node) -> Option<MapShape> {
    let arguments = call.nodes("arguments");
    let [mapped] = arguments.as_slice() else { return None };
    if !mapped.is("CallExpression") || mapped.flag("optional") {
        return None;
    }
    let callee = mapped
        .node("callee")
        .filter(|callee| callee.is("MemberExpression") && !callee.flag("computed") && !callee.flag("optional"))?;
    let given = mapped.nodes("arguments");
    let [callback] = given.as_slice() else { return None };
    (is_identifier(callee.node("property"), "map") && !callback.is("SpreadElement")).then_some(MapShape {
        receiver: callee.node("object")?,
        callback: *callback,
    })
}

fn next_receiver(node: Node) -> Option<Node> {
    if node.is("MemberExpression") {
        return node.node("object");
    }
    node.is("CallExpression")
        .then(|| node.node("callee"))
        .flatten()
        .filter(|callee| callee.is("MemberExpression"))?
        .node("object")
}

/// `mayBeSparse`: `map` skips the holes of such a list, and a helper that walks it does not.
pub fn may_be_sparse(receiver: Node) -> bool {
    let mut current = Some(receiver);
    while let Some(node) = current {
        let constructed = node.is("NewExpression") || node.is("CallExpression");
        if constructed && is_identifier(node.node("callee"), "Array") {
            return true;
        }
        if node.is("ArrayExpression") {
            return node.list("elements").iter().any(Option::is_none);
        }
        current = next_receiver(node);
    }
    false
}

fn uses_caller_state(function: Node) -> bool {
    !function.is("ArrowFunctionExpression")
        && function.node("body").is_some_and(|body| {
            body.subtree()
                .any(|node| node.is("ThisExpression") || is_identifier(Some(node), "arguments"))
        })
}

/// `callbackFunction`: whether the callback is a known function that reads only the item.
pub fn takes_only_the_item<'v>(env: &Env<'_, '_, 'v>, callback: Node<'v>) -> bool {
    let function = if is_function(callback) {
        Some(callback)
    } else {
        env.resolve_function(Some(callback)).filter(|found| is_function(*found))
    };
    function.is_some_and(|function| {
        let params = function.nodes("params");
        params.len() <= 1 && !params.iter().any(|param| param.is("RestElement")) && !uses_caller_state(function)
    })
}

fn is_called_mutator(member: Node, parent: Node) -> bool {
    if !parent.is("CallExpression") || parent.node("callee") != Some(member) {
        return false;
    }
    let property = member.node("property");
    if !member.flag("computed") {
        return name_of(property).is_some_and(|name| MUTATORS.contains(&name.as_str()));
    }
    let named = property.filter(|property| property.is("Literal"));
    named.is_none_or(|key| string_value(Some(key)).is_some_and(|name| MUTATORS.contains(&name.as_str())))
}

fn is_write_target(member: Node, parent: Node) -> bool {
    match parent.kind() {
        "UpdateExpression" | "ArrayPattern" | "RestElement" => true,
        "AssignmentExpression" | "AssignmentPattern" | "ForOfStatement" | "ForInStatement" => {
            parent.node("left") == Some(member)
        }
        "UnaryExpression" => parent.text("operator").as_deref() == Some("delete"),
        "Property" => {
            parent.node("value") == Some(member) && parent.parent().is_some_and(|holder| holder.is("ObjectPattern"))
        }
        _ => false,
    }
}

fn is_read_only_use(identifier: Node) -> bool {
    let Some(parent) = identifier.parent() else {
        return false;
    };
    match parent.kind() {
        "MemberExpression" if parent.node("object") == Some(identifier) => parent
            .parent()
            .is_some_and(|holder| !is_called_mutator(parent, holder) && !is_write_target(parent, holder)),
        "SpreadElement" => parent.parent().is_some_and(|holder| holder.is("ArrayExpression")),
        "ForOfStatement" => parent.node("right") == Some(identifier),
        _ => false,
    }
}

/// `isStableReceiver`: a new list, or a `const` one that nothing changes and the callback doesn't read.
pub fn is_stable_receiver<'v>(scopes: &Scopes<'_, 'v>, shape: &MapShape<'v>) -> bool {
    let target = unwrapped(shape.receiver);
    if FRESH.contains(&target.kind()) {
        return true;
    }
    let symbol = Some(target)
        .filter(|target| target.is("Identifier"))
        .and_then(|target| scopes.variable_named(target));
    let Some(symbol) = symbol else { return false };
    let definitions = scopes.defs(symbol);
    let [definition] = definitions.as_slice() else {
        return false;
    };
    let constant = definition.kind == DefKind::Variable
        && definition
            .node
            .parent()
            .is_some_and(|declaration| declaration.text("kind").as_deref() == Some("const"));
    constant
        && scopes.references_with_types(symbol).iter().all(|reference| {
            let identifier = reference.identifier;
            identifier == definition.name
                || (!reference.write && !holds(shape.callback, identifier) && is_read_only_use(identifier))
        })
}
