//! Ported from `keyed/owners/creations.mts`: whether calls of the same file make the owner of a map.
use crate::typescript::rules::support::nodes::{is_function, name_of};
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;

pub fn function_binding(function: Node) -> Option<Node> {
    if matches!(function.kind(), "FunctionDeclaration" | "ClassDeclaration") {
        return function.node("id");
    }
    function
        .parent()
        .filter(|parent| parent.is("VariableDeclarator"))?
        .node("id")
        .filter(|id| id.is("Identifier"))
}

fn named_creations<'v>(scopes: &Scopes<'_, 'v>, maker: Node<'v>) -> Vec<Node<'v>> {
    let Some(variable) = function_binding(maker).and_then(|name| scopes.variable_named(name)) else {
        return Vec::new();
    };
    let made = scopes.references(variable).into_iter().filter_map(|reference| {
        let parent = reference.identifier.parent()?;
        let creates = matches!(parent.kind(), "CallExpression" | "NewExpression")
            && parent.node("callee") == Some(reference.identifier);
        creates.then_some(parent)
    });
    made.collect()
}

fn method_of(maker: Node) -> Option<Node> {
    maker.parent().filter(|parent| parent.is("MethodDefinition"))
}

fn method_creations(method: Node) -> Vec<Node> {
    let Some((key, body)) = method.node("key").zip(method.parent()) else {
        return Vec::new();
    };
    let class_name = body.parent().and_then(|class| name_of(class.node("id")));
    let is_owner =
        |object: Node| object.is("ThisExpression") || (class_name.is_some() && name_of(Some(object)) == class_name);
    let calls = body.descendants().into_iter().filter(|node| {
        let callee = node
            .node("callee")
            .filter(|callee| node.is("CallExpression") && callee.is("MemberExpression") && !callee.flag("computed"));
        callee
            .and_then(|callee| callee.node("property").zip(callee.node("object")))
            .is_some_and(|(property, object)| {
                property.kind() == key.kind() && name_of(Some(property)) == name_of(Some(key)) && is_owner(object)
            })
    });
    calls.collect()
}

fn creations_of<'v>(scopes: &Scopes<'_, 'v>, maker: Node<'v>) -> Vec<Node<'v>> {
    method_of(maker).map_or_else(|| named_creations(scopes, maker), method_creations)
}

fn is_constructor(node: Node) -> bool {
    node.is("MethodDefinition") && node.text("kind").as_deref() == Some("constructor")
}

fn class_holding(creation: Node) -> Option<Node> {
    let member = creation
        .ancestors()
        .find(|ancestor| ancestor.is("PropertyDefinition") || is_constructor(*ancestor))?;
    if member.flag("static") {
        None
    } else {
        member.parent()?.parent()
    }
}

fn is_per_call(creation: Node, maker: Node) -> bool {
    creation.ancestors().any(is_function) && !(method_of(maker).is_some() && creation.ancestors().any(is_constructor))
}

pub fn is_made_in_calls<'v>(scopes: &Scopes<'_, 'v>, maker: Node<'v>) -> bool {
    let mut makers = vec![maker];
    let mut at = 0;
    while let Some(current) = makers.get(at).copied() {
        let creations = creations_of(scopes, current);
        if creations.iter().any(|creation| is_per_call(*creation, current)) {
            return true;
        }
        for holder in creations.into_iter().filter_map(class_holding) {
            if !makers.contains(&holder) {
                makers.push(holder);
            }
        }
        at += 1;
    }
    false
}
