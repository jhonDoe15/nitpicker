//! Whether the teardown checks a variable before the write: a condition around it, an earlier `if` that leaves, or
//! an earlier assertion.
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use oxc_semantic::SymbolId;

const EXITS: [&str; 2] = ["ReturnStatement", "ThrowStatement"];
const ASSERTIONS: [&str; 3] = ["assert", "expect", "invariant"];

fn mentions(scopes: &Scopes, symbol: SymbolId, node: Node) -> bool {
    std::iter::once(node).chain(node.subtree()).any(|each| each.is("Identifier") && scopes.referenced(each) == Some(symbol))
}

fn condition_around(scopes: &Scopes, symbol: SymbolId, ancestor: Node, inner: Node) -> bool {
    let test = match ancestor.kind() {
        "IfStatement" | "ConditionalExpression" | "WhileStatement" => ancestor.node("test"),
        "LogicalExpression" => ancestor.node("left"),
        _ => None,
    };
    test.is_some_and(|test| !test.contains(inner) && mentions(scopes, symbol, test))
}

fn leaves(statement: Node) -> bool {
    std::iter::once(statement).chain(statement.subtree()).any(|each| EXITS.contains(&each.kind()))
}

fn asserted(statement: Node) -> bool {
    statement.is("ExpressionStatement")
        && statement.subtree().any(|each| {
            each.is("CallExpression") && each.node("callee").and_then(|callee| callee.name()).is_some_and(|name| ASSERTIONS.contains(&name.as_ref()))
        })
}

fn earlier_check(scopes: &Scopes, symbol: SymbolId, block: Node, inner: Node) -> bool {
    block.nodes("body").into_iter().take_while(|statement| !statement.contains(inner)).any(|statement| {
        let exit = statement.is("IfStatement")
            && statement.node("test").is_some_and(|test| mentions(scopes, symbol, test))
            && statement.node("consequent").is_some_and(leaves);
        exit || (asserted(statement) && mentions(scopes, symbol, statement))
    })
}

pub fn guarded(scopes: &Scopes, symbol: SymbolId, call: Node, teardown: Node) -> bool {
    call.ancestors().take_while(|ancestor| *ancestor != teardown).any(|ancestor| {
        condition_around(scopes, symbol, ancestor, call) || (ancestor.is("BlockStatement") && earlier_check(scopes, symbol, ancestor, call))
    })
}
