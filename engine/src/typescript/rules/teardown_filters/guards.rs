//! Whether the teardown looks at a variable before the write: a condition around it, or any earlier use that is
//! not itself a bulk filter, which covers checks, assertions and writes the client rejects without the value.
use super::bulk_write;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use oxc_semantic::SymbolId;

fn mentions(scopes: &Scopes, symbol: SymbolId, node: Node) -> bool {
    std::iter::once(node)
        .chain(node.subtree())
        .any(|each| each.is("Identifier") && scopes.referenced(each) == Some(symbol))
}

fn condition_around(scopes: &Scopes, symbol: SymbolId, ancestor: Node, inner: Node) -> bool {
    let test = match ancestor.kind() {
        "IfStatement" | "ConditionalExpression" | "WhileStatement" => ancestor.node("test"),
        "LogicalExpression" => ancestor.node("left"),
        _ => None,
    };
    test.is_some_and(|test| !test.contains(inner) && mentions(scopes, symbol, test))
}

fn only_filters(reference: Node, teardown: Node) -> bool {
    reference
        .ancestors()
        .take_while(|ancestor| *ancestor != teardown)
        .any(|ancestor| {
            let stored = ancestor.is("ObjectExpression")
                && ancestor.parent().is_some_and(|parent| parent.is("VariableDeclarator"));
            stored || (ancestor.is("CallExpression") && bulk_write(ancestor).is_some())
        })
}

fn used_before(scopes: &Scopes, symbol: SymbolId, call: Node, teardown: Node) -> bool {
    scopes.references(symbol).iter().any(|reference| {
        let identifier = reference.identifier;
        teardown.contains(identifier) && identifier.end() <= call.start() && !only_filters(identifier, teardown)
    })
}

pub fn guarded(scopes: &Scopes, symbol: SymbolId, call: Node, teardown: Node) -> bool {
    used_before(scopes, symbol, call, teardown)
        || call
            .ancestors()
            .take_while(|ancestor| *ancestor != teardown)
            .any(|ancestor| condition_around(scopes, symbol, ancestor, call))
}
