//! `scope-names.mts`: the names an expression reads and the variables they reach through what is written to them.
use super::writes::write_exprs;
use crate::typescript::rules::security_values::variable_of;
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::Node;
use oxc_semantic::SymbolId;
use std::collections::HashSet;

const TYPE_CONTEXTS: &[&str] = &[
    "TSTypeAnnotation", "TSTypeParameterInstantiation", "TSTypeParameterDeclaration", "TSTypeReference", "TSTypeAliasDeclaration",
    "TSInterfaceDeclaration",
];
const MAX_DEPTH: usize = 8;

/// `isAuthName`.
pub fn is_auth_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.ends_with("token") || lower.ends_with("credential") || lower.ends_with("credentials")
}

/// `depthFirst(node, nodeChildren)`: the node and everything under it, parents first, in key order.
pub fn preorder(node: Node) -> Vec<Node> {
    let mut found = Vec::new();
    let mut pending = vec![node];
    while let Some(current) = pending.pop() {
        found.push(current);
        pending.extend(current.children().into_iter().rev());
    }
    found
}

fn is_read_position(identifier: Node) -> bool {
    let Some(parent) = identifier.parent() else { return true };
    if parent.is("MemberExpression") && parent.node("property") == Some(identifier) {
        return parent.flag("computed");
    }
    if parent.is("Property") && parent.node("key") == Some(identifier) {
        return parent.flag("computed") || parent.flag("shorthand");
    }
    true
}

/// `identifiersIn`.
pub fn identifiers_in(node: Node) -> Vec<Node> {
    preorder(node)
        .into_iter()
        .filter(|inner| inner.is("Identifier") && is_read_position(*inner) && !inner.ancestors().any(|ancestor| TYPE_CONTEXTS.contains(&ancestor.kind())))
        .collect()
}

/// `isFunctionNode`.
pub fn is_function_node(node: Node) -> bool {
    matches!(node.kind(), "FunctionDeclaration" | "FunctionExpression" | "ArrowFunctionExpression")
}

/// `enclosingFunction`.
pub fn enclosing_function(node: Node) -> Option<Node> {
    node.ancestors().find(|ancestor| is_function_node(*ancestor))
}

/// `scopeContains(getScope(function), variable.scope)`: the variable lives in the function's scope or one inside it.
pub fn within_function(scopes: &Scopes, function: Node, symbol: SymbolId) -> bool {
    let defs = scopes.defs(symbol);
    match scopes.scope_of(symbol) {
        Some((_, block)) => {
            let own_name = block == function && defs.first().is_some_and(|definition| definition.kind == DefKind::FunctionName && definition.node == function);
            function.contains(block) && !own_name
        }
        None => defs.first().is_some_and(|definition| function.contains(definition.name)),
    }
}

/// `isBareCallee`.
pub fn is_bare_callee(identifier: Node) -> bool {
    identifier.parent().is_some_and(|parent| parent.is("CallExpression") && parent.node("callee") == Some(identifier))
}

/// `isCalleeUse`.
pub fn is_callee_use(identifier: Node) -> bool {
    let Some(parent) = identifier.parent() else { return false };
    if parent.is("CallExpression") && parent.node("callee") == Some(identifier) {
        return true;
    }
    parent.is("MemberExpression")
        && parent.node("object") == Some(identifier)
        && parent.parent().is_some_and(|call| call.is("CallExpression") && call.node("callee") == Some(parent))
}

/// The variables a name is written from, through everything written to them, eight steps deep, with the names that
/// reach them.
pub fn reached_variables<'v>(scopes: &Scopes<'_, 'v>, start: Node<'v>, within: Node<'v>) -> Vec<(SymbolId, Vec<Node<'v>>)> {
    let mut visited: HashSet<SymbolId> = HashSet::new();
    let resolve = |identifier: Node<'v>| variable_of(scopes, identifier).filter(|symbol| within_function(scopes, within, *symbol));
    let mut reached: Vec<(Node<'v>, usize)> = Vec::new();
    for identifier in identifiers_in(start) {
        let mut pending = vec![(identifier, 0usize)];
        while let Some((current, depth)) = pending.pop() {
            reached.push((current, depth));
            let Some(symbol) = resolve(current) else { continue };
            if visited.contains(&symbol) || depth >= MAX_DEPTH {
                continue;
            }
            visited.insert(symbol);
            let written: Vec<(Node, usize)> = write_exprs(scopes, symbol).into_iter().flat_map(identifiers_in).map(|inner| (inner, depth + 1)).collect();
            pending.extend(written.into_iter().rev());
        }
    }
    let mut found: Vec<(SymbolId, Vec<Node<'v>>)> = Vec::new();
    for (identifier, _) in reached {
        let Some(symbol) = resolve(identifier) else { continue };
        match found.iter_mut().find(|(known, _)| *known == symbol) {
            Some((_, uses)) => uses.push(identifier),
            None => found.push((symbol, vec![identifier])),
        }
    }
    found
}
