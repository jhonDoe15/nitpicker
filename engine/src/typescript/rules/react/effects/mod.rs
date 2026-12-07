//! The effect rules: `react-no-effect-data-fetching`, `react-effect-needs-dependencies`,
//! `react-no-effect-event-handling`, `react-no-effect-derived-state` and `react-no-leaked-effect-resource`.
pub mod data_fetching;
pub mod dependencies;
pub mod derived_state;
pub mod event_handling;
pub mod resources;

use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use oxc_semantic::SymbolId;

/// `calleeNameOf`: a called name, or the name of the member called.
pub fn callee_name(callee: Node) -> Option<String> {
    if callee.is("Identifier") {
        return super::name_of(Some(callee));
    }
    if callee.is("MemberExpression") && !callee.flag("computed") { super::name_of(callee.node("property")) } else { None }
}

/// The argument at an index, when there is one and it is no hole.
pub fn argument(call: Node, index: usize) -> Option<Node> {
    call.list("arguments").get(index).copied().flatten()
}

/// `sourceCode.getDeclaredVariables(declarator)`: the variables its pattern declares, in source order. A `var` that
/// redeclares a `catch` parameter is the variable the function scope holds.
pub fn declared_variables(scopes: &Scopes, declarator: Node) -> Vec<SymbolId> {
    let Some(id) = declarator.node("id") else { return Vec::new() };
    let mut found = Vec::new();
    for identifier in id.descendants().into_iter().filter(|node| node.is("Identifier")) {
        let Some(symbol) = scopes.variable_named(identifier) else { continue };
        let declares = scopes.defs(symbol).iter().any(|definition| definition.node == declarator && definition.name == identifier);
        let symbol = match super::catching_clause(scopes, symbol, identifier) {
            Some(_) => hoisted(scopes, identifier).unwrap_or(symbol),
            None => symbol,
        };
        if declares && !found.contains(&symbol) {
            found.push(symbol);
        }
    }
    found
}

/// The variable a `var` name has in the scope it hoists to: the closest function's, or the program's.
fn hoisted(scopes: &Scopes, identifier: Node) -> Option<SymbolId> {
    let function = identifier.ancestors().find(|ancestor| super::is_function(*ancestor));
    let start = function.and_then(|function| function.node("body")).map_or(0, |body| body.start());
    scopes.variable_by_name(&identifier.name()?, start)
}

/// `identifier.parent` is a call of it.
pub fn called_by(identifier: Node) -> Option<Node> {
    identifier.parent().filter(|parent| parent.is("CallExpression") && parent.node("callee") == Some(identifier))
}
