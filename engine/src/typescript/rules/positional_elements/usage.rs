//! `positional-usage`: which uses of an element test it, which use it unchecked, and the element a `.map` callback
//! returns into a list that a later callback reads unchecked.
use crate::typescript::rules::handlers::walk::is_function;
use crate::typescript::rules::signatures::name_of;
use crate::typescript::rules::support::scope::{Reference, Scopes};
use crate::typescript::rules::support::view::Node;

const ITERATORS: [&str; 4] = ["map", "flatMap", "forEach", "filter"];
const ALWAYS_GUARDS: [&str; 3] = ["LogicalExpression", "UnaryExpression", "AssignmentPattern"];
const GUARD_OPERATORS: [&str; 4] = ["===", "!==", "==", "!="];

/// `isCallback`: the first argument of `.map`, `.flatMap`, `.forEach` or `.filter`.
pub fn is_callback(function: Node) -> bool {
    let Some(parent) = function.parent().filter(|parent| parent.is("CallExpression")) else {
        return false;
    };
    let first = parent.list("arguments").first().copied().flatten() == Some(function);
    first
        && parent.node("callee").is_some_and(|callee| {
            callee.is("MemberExpression")
                && !callee.flag("computed")
                && name_of(callee.node("property")).is_some_and(|name| ITERATORS.contains(&name.as_str()))
        })
}

fn is_optional_use(parent: Node, reference: Node) -> bool {
    if parent.is("MemberExpression") {
        return parent.node("object") == Some(reference) && parent.flag("optional");
    }
    parent.is("CallExpression") && parent.node("callee") == Some(reference) && parent.flag("optional")
}

pub fn is_guard(reference: Node) -> bool {
    let Some(parent) = reference.parent() else { return false };
    if ALWAYS_GUARDS.contains(&parent.kind()) {
        return true;
    }
    if parent.is("IfStatement") || parent.is("ConditionalExpression") {
        return parent.node("test") == Some(reference);
    }
    if parent.is("BinaryExpression") {
        return parent
            .text("operator")
            .is_some_and(|operator| GUARD_OPERATORS.contains(&operator.as_ref()));
    }
    is_optional_use(parent, reference)
}

pub fn is_unchecked(reference: Node) -> bool {
    let Some(parent) = reference.parent() else { return false };
    if parent.is("MemberExpression") {
        return parent.node("object") == Some(reference) && !parent.flag("optional");
    }
    parent.is("CallExpression") && parent.nodes("arguments").contains(&reference)
}

fn is_returned(reference: Node) -> bool {
    reference.parent().is_some_and(|parent| {
        parent.is("ReturnStatement") || (parent.is("ArrowFunctionExpression") && parent.node("body") == Some(reference))
    })
}

fn collected_variable(call: Node) -> Option<Node> {
    let mut holder = call;
    let parent = call.parent()?;
    if parent.is("SpreadElement") {
        holder = parent.parent().filter(|array| array.is("ArrayExpression"))?;
    }
    let declarator = holder
        .parent()
        .filter(|declarator| declarator.is("VariableDeclarator") && declarator.node("init") == Some(holder))?;
    declarator.node("id").filter(|id| id.is("Identifier"))
}

fn mapping_callback_of(reference: Node) -> Option<Node> {
    let member = reference
        .parent()
        .filter(|member| member.is("MemberExpression") && member.node("object") == Some(reference))?;
    let call = member
        .parent()
        .filter(|call| call.is("CallExpression") && call.node("callee") == Some(member))?;
    call.list("arguments")
        .first()
        .copied()
        .flatten()
        .filter(|callback| is_function(*callback) && is_callback(*callback))
}

/// `variable.references` of the variable a declared name binds, the declaring name left out.
pub fn uses_of<'s>(scopes: &Scopes<'_, 's>, name: Node<'s>) -> Vec<Reference<'s>> {
    scopes
        .variable_named(name)
        .map(|symbol| scopes.references(symbol))
        .unwrap_or_default()
        .into_iter()
        .filter(|reference| reference.identifier != name)
        .collect()
}

fn first_parameter_use<'s>(scopes: &Scopes<'_, 's>, callback: Node<'s>) -> Option<Node<'s>> {
    let first = callback
        .list("params")
        .first()
        .copied()
        .flatten()
        .filter(|first| first.is("Identifier"))?;
    // getDeclaredVariables lists the name of a function expression before its parameters.
    if callback.is("FunctionExpression") && callback.node("id").is_some_and(|id| id.name() == first.name()) {
        return None;
    }
    let uses = uses_of(scopes, first);
    if uses.iter().any(|use_| is_guard(use_.identifier)) {
        return None;
    }
    uses.iter()
        .find(|use_| is_unchecked(use_.identifier))
        .map(|use_| use_.identifier)
}

fn later_use<'s>(scopes: &Scopes<'_, 's>, collected: Node<'s>) -> Option<Node<'s>> {
    let symbol = scopes.variable_named(collected)?;
    scopes.references(symbol).into_iter().find_map(|reference| {
        mapping_callback_of(reference.identifier).and_then(|callback| first_parameter_use(scopes, callback))
    })
}

/// `returnedElementUse`: an element a `.map` callback returns, read unchecked by a callback over the collected list.
pub fn returned_element_use<'s>(
    scopes: &Scopes<'_, 's>,
    function: Node<'s>,
    references: &[Reference<'s>],
) -> Option<Node<'s>> {
    let call = function.parent()?;
    let mapped = is_callback(function)
        && call
            .node("callee")
            .and_then(|callee| name_of(callee.node("property")))
            .as_deref()
            == Some("map");
    if !mapped || !references.iter().any(|reference| is_returned(reference.identifier)) {
        return None;
    }
    later_use(scopes, collected_variable(call)?)
}
