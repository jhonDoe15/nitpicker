//! Whether an object is built on every call of its function, or kept. Ported from `reuse/reusable-object-per-call.mts`.
use crate::typescript::rules::support::nodes::{is_called, is_function};
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use oxc_semantic::SymbolId;

const ONCE_HOSTS: [&str; 5] = ["useMemo", "useState", "once", "memoize", "lazy"];
const KEEPING_OPERATORS: [&str; 2] = ["??=", "||="];

pub fn variable_of(scopes: &Scopes, identifier: Node) -> Option<SymbolId> {
    scopes.declared_named(identifier)
}

pub fn runs_once(function: Node) -> bool {
    let Some(parent) = function.parent() else { return false };
    (parent.is("MethodDefinition") && parent.text("kind").as_deref() == Some("constructor"))
        || (parent.is("CallExpression")
            && parent.node("callee").is_some_and(|callee| {
                callee.is("Identifier") && callee.name().is_some_and(|name| ONCE_HOSTS.contains(&name.as_ref()))
            })
            && parent.nodes("arguments").contains(&function))
}

fn declared_outside(scopes: &Scopes, target: Node, function: Node) -> bool {
    let symbol = if target.is("Identifier") {
        variable_of(scopes, target)
    } else {
        None
    };
    let declaration = symbol
        .and_then(|symbol| scopes.defs(symbol).into_iter().next())
        .map(|definition| definition.node);
    declaration.is_some_and(|declaration| {
        declaration != function && !declaration.ancestors().any(|ancestor| ancestor == function)
    })
}

fn is_store_call(node: Node, value: Node) -> bool {
    node.is("CallExpression")
        && node.node("callee").is_some_and(|callee| {
            callee.is("MemberExpression")
                && !callee.flag("computed")
                && callee.node("property").and_then(|property| property.name()).as_deref() == Some("set")
        })
        && node.nodes("arguments").contains(&value)
}

fn handed_out(node: Node, function: Node) -> bool {
    let mut value = node;
    while let Some(parent) = value
        .parent()
        .filter(|parent| parent.is("Property") && parent.node("value") == Some(value))
    {
        let Some(object) = parent.parent() else { break };
        value = object;
    }
    let Some(parent) = value.parent() else { return false };
    parent.is("ReturnStatement")
        || (parent == function && function.node("body") == Some(value))
        || is_store_call(parent, value)
}

fn in_returned_function(identifier: Node, function: Node) -> bool {
    identifier
        .ancestors()
        .any(|ancestor| is_function(ancestor) && ancestor != function && handed_out(ancestor, function))
}

fn escapes(scopes: &Scopes, target: Node, function: Node) -> bool {
    let symbol = if target.is("Identifier") {
        variable_of(scopes, target)
    } else {
        None
    };
    symbol.is_some_and(|symbol| {
        scopes.references(symbol).iter().any(|reference| {
            handed_out(reference.identifier, function) || in_returned_function(reference.identifier, function)
        })
    })
}

fn kept(scopes: &Scopes, node: Node, function: Node) -> bool {
    if handed_out(node, function) {
        return true;
    }
    let Some(parent) = node.parent() else { return false };
    if parent.is("VariableDeclarator") && parent.node("init") == Some(node) {
        return parent.node("id").is_some_and(|id| escapes(scopes, id, function));
    }
    if parent.is("AssignmentExpression") && parent.node("right") == Some(node) {
        let Some(left) = parent.node("left") else { return false };
        return parent
            .text("operator")
            .is_some_and(|operator| KEEPING_OPERATORS.contains(&operator.as_ref()))
            || left.is("MemberExpression")
            || declared_outside(scopes, left, function)
            || escapes(scopes, left, function);
    }
    false
}

pub fn enclosing_function(node: Node) -> Option<Node> {
    let place = node.ancestors().find(|ancestor| {
        matches!(ancestor.kind(), "PropertyDefinition" | "StaticBlock")
            || (is_function(*ancestor) && !is_called(*ancestor))
    })?;
    is_function(place).then_some(place)
}

pub fn in_catch(node: Node, function: Node) -> bool {
    node.ancestors()
        .take_while(|ancestor| *ancestor != function)
        .any(|ancestor| ancestor.is("CatchClause"))
}

pub fn per_call(scopes: &Scopes, node: Node) -> bool {
    enclosing_function(node)
        .is_some_and(|function| !runs_once(function) && !in_catch(node, function) && !kept(scopes, node, function))
}

/// `memberOf`: the plain `.name` access the node is the object of.
pub fn member_of(node: Node) -> Option<Node> {
    let parent = node.parent()?;
    let plain = parent.is("MemberExpression")
        && parent.node("object") == Some(node)
        && !parent.flag("computed")
        && parent
            .node("property")
            .is_some_and(|property| property.is("Identifier"));
    plain.then_some(parent)
}
