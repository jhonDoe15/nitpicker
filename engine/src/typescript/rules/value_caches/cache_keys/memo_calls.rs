//! `memo-key-inputs.mts`: the calls on a cache, and whether the cache outlives the function that fills it.
use super::scope_names::within_function;
use super::writes::write_exprs;
use crate::typescript::rules::runtime::globals::{arguments_owner, is_built_in};
use crate::typescript::rules::security_values::variable_of;
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::{Node, View};
use oxc_semantic::SymbolId;

/// `memberRoot`: the object under the plain member reads of a node.
pub fn member_root(start: Node) -> Node {
    let mut current = start;
    while current.is("MemberExpression") {
        match current.node("object") {
            Some(object) => current = object,
            None => break,
        }
    }
    current
}

fn reads_outer_cache(scopes: &Scopes, function: Node, symbol: SymbolId) -> bool {
    write_exprs(scopes, symbol).into_iter().any(|written| {
        std::iter::once(written).chain(written.subtree()).any(|node| {
            let outer = if node.is("Identifier") {
                variable_of(scopes, node)
            } else {
                None
            };
            outer.is_some_and(|outer| {
                !within_function(scopes, function, outer)
                    && scopes
                        .defs(outer)
                        .iter()
                        .all(|definition| definition.kind != DefKind::ImportBinding)
            })
        })
    })
}

/// A name ESLint declares in a scope outside `function` without definitions: a built-in global, or the `arguments`
/// of an enclosing non-arrow function.
fn outer_implicit_global(function: Node, identifier: Node) -> bool {
    let Some(name) = identifier.name() else { return false };
    if name == "arguments" {
        return arguments_owner(identifier)
            .is_some_and(|owner| owner != function && !owner.ancestors().any(|ancestor| ancestor == function));
    }
    is_built_in(&name)
}

/// `outlivesCall`.
pub fn outlives_call(scopes: &Scopes, function: Node, call: Node) -> bool {
    let Some(callee) = call.node("callee") else {
        return false;
    };
    let start = if callee.is("MemberExpression") {
        callee.node("object").unwrap_or(callee)
    } else {
        callee
    };
    let shared = start.is("MemberExpression");
    let root = member_root(start);
    if root.is("ThisExpression") {
        return shared;
    }
    let symbol = if root.is("Identifier") {
        variable_of(scopes, root)
    } else {
        None
    };
    let Some(symbol) = symbol else {
        return root.is("Identifier") && outer_implicit_global(function, root);
    };
    if !within_function(scopes, function, symbol) {
        return true;
    }
    let is_parameter = scopes
        .defs(symbol)
        .iter()
        .any(|definition| definition.kind == DefKind::Parameter);
    !is_parameter && reads_outer_cache(scopes, function, symbol)
}

/// `returnsCached`: a returned value is, or was written from, one of the reading calls.
pub fn returns_cached(scopes: &Scopes, function: Node, readers: &[Node]) -> bool {
    let is_reader = |node: Node| node.is("CallExpression") && readers.contains(&node);
    let Some(body) = function.node("body") else {
        return false;
    };
    body.descendants()
        .into_iter()
        .filter(|node| node.is("ReturnStatement") && node.node("argument").is_some())
        .any(|statement| {
            statement.descendants().into_iter().any(|node| {
                if is_reader(node) {
                    return true;
                }
                let symbol = if node.is("Identifier") {
                    variable_of(scopes, node)
                } else {
                    None
                };
                symbol.is_some_and(|symbol| {
                    write_exprs(scopes, symbol)
                        .into_iter()
                        .any(|written| std::iter::once(written).chain(written.subtree()).any(is_reader))
                })
            })
        })
}

/// `isClearedInFile`: some `.clear()` call in the file is on the same receiver text.
pub fn is_cleared_in_file(view: &View, text: &str, receiver: &str) -> bool {
    view.nodes().any(|node| {
        let callee = node
            .node("callee")
            .filter(|callee| node.is("CallExpression") && callee.is("MemberExpression"));
        callee.is_some_and(|callee| {
            callee
                .node("property")
                .is_some_and(|property| property.is("Identifier") && property.name().as_deref() == Some("clear"))
                && callee
                    .node("object")
                    .is_some_and(|object| text.get(object.start() as usize..object.end() as usize) == Some(receiver))
        })
    })
}
