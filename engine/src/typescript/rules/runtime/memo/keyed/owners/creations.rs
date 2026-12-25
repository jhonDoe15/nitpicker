//! Ported from `keyed/owners/creations.mts`: whether calls of the same file make the owner of a map.
use crate::typescript::rules::lifecycles::close_scopes::is_function;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;

pub fn function_binding(function: Node) -> Option<Node> {
    if matches!(function.kind(), "FunctionDeclaration" | "ClassDeclaration") {
        return function.node("id");
    }
    function.parent().filter(|parent| parent.is("VariableDeclarator"))?.node("id").filter(|id| id.is("Identifier"))
}

fn creations_of<'v>(scopes: &Scopes<'_, 'v>, maker: Node<'v>) -> Vec<Node<'v>> {
    let Some(variable) = function_binding(maker).and_then(|name| scopes.variable_named(name)) else {
        return Vec::new();
    };
    let made = scopes.references(variable).into_iter().filter_map(|reference| {
        let parent = reference.identifier.parent()?;
        let creates = matches!(parent.kind(), "CallExpression" | "NewExpression") && parent.node("callee") == Some(reference.identifier);
        creates.then_some(parent)
    });
    made.collect()
}

fn class_holding(creation: Node) -> Option<Node> {
    let field = creation.ancestors().find(|ancestor| ancestor.is("PropertyDefinition")).filter(|field| !field.flag("static"))?;
    field.parent()?.parent()
}

pub fn is_made_in_calls<'v>(scopes: &Scopes<'_, 'v>, maker: Node<'v>) -> bool {
    let mut makers = vec![maker];
    let mut at = 0;
    while let Some(current) = makers.get(at).copied() {
        let creations = creations_of(scopes, current);
        if creations.iter().any(|creation| creation.ancestors().any(is_function)) {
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
