//! The null checks around a `.current` access that let render initialize a ref once: `getNullCheckBranch`,
//! `isGuardTestAccess`, `getGuardDisposition` and `isAfterTerminatingNonNullGuard`.
use super::super::{is_function, is_type_expression};
use super::resolver::Resolver;
use crate::typescript::rules::react_x::unwrap;
use crate::typescript::rules::support::view::Node;
use oxc_semantic::SymbolId;

#[derive(Clone, Copy, PartialEq)]
pub enum Branch {
    Consequent,
    Alternate,
}

/// `getNullCheckBranch`: the branch of the test where this ref's value is null or undefined.
pub fn null_branch(resolver: &Resolver, test: Node, identity: SymbolId) -> Option<Branch> {
    let unwrapped = unwrap(test);
    if unwrapped.is("UnaryExpression") && unwrapped.text("operator").as_deref() == Some("!") {
        let inner = unwrap(unwrapped.node("argument")?);
        if !inner.is("BinaryExpression") {
            return None;
        }
        return match null_branch(resolver, inner, identity)? {
            Branch::Consequent => Some(Branch::Alternate),
            Branch::Alternate => Some(Branch::Consequent),
        };
    }
    let operator = unwrapped
        .text("operator")
        .filter(|_| unwrapped.is("BinaryExpression"))?;
    if !matches!(operator.as_ref(), "===" | "==" | "!==" | "!=") {
        return None;
    }
    let (left, right) = (unwrap(unwrapped.node("left")?), unwrap(unwrapped.node("right")?));
    let matches = |checked: Node, nullish: Node| resolver.is_checked(checked, identity) && resolver.is_nullish(nullish);
    if !matches(left, right) && !matches(right, left) {
        return None;
    }
    Some(if matches!(operator.as_ref(), "===" | "==") {
        Branch::Consequent
    } else {
        Branch::Alternate
    })
}

/// `isGuardTestAccess`: the access is the null check of an `if`.
pub fn is_guard_test(resolver: &Resolver, node: Node, identity: SymbolId) -> bool {
    let mut current = node;
    while let Some(parent) = current.parent().filter(|parent| is_type_expression(*parent)) {
        current = parent;
    }
    if let Some(parent) = current.parent().filter(|parent| parent.is("BinaryExpression")) {
        current = parent;
    }
    if let Some(parent) = current
        .parent()
        .filter(|parent| parent.is("UnaryExpression") && parent.text("operator").as_deref() == Some("!"))
    {
        current = parent;
    }
    let Some(statement) = current
        .parent()
        .filter(|parent| parent.is("IfStatement") && parent.node("test") == Some(current))
    else {
        return false;
    };
    statement
        .node("test")
        .is_some_and(|test| null_branch(resolver, test, identity).is_some())
}

/// `getGuardDisposition`: whether the closest null-checking `if` around the access holds it in its null branch.
pub fn in_null_branch(resolver: &Resolver, node: Node, identity: SymbolId) -> Option<bool> {
    let mut child = node;
    for current in node.ancestors() {
        if is_function(current) {
            return None;
        }
        if current.is("IfStatement") {
            let actual = if current.node("consequent") == Some(child) {
                Some(Branch::Consequent)
            } else if current.node("alternate") == Some(child) {
                Some(Branch::Alternate)
            } else {
                None
            };
            let null = current
                .node("test")
                .and_then(|test| null_branch(resolver, test, identity));
            if let (Some(actual), Some(null)) = (actual, null) {
                return Some(actual == null);
            }
        }
        child = current;
    }
    None
}

/// `isUnconditionallyTerminating`.
fn terminates(statement: Node) -> bool {
    match statement.kind() {
        "ReturnStatement" | "ThrowStatement" => true,
        "BlockStatement" => statement.nodes("body").last().is_some_and(|last| terminates(*last)),
        "IfStatement" => {
            let alternate = statement.node("alternate");
            alternate.is_some_and(terminates) && statement.node("consequent").is_some_and(terminates)
        }
        _ => false,
    }
}

/// `isAfterTerminatingNonNullGuard`: an earlier `if` of the same block leaves when the ref is set.
pub fn after_terminating_guard(resolver: &Resolver, node: Node, identity: SymbolId) -> bool {
    let mut statement = node;
    let block = loop {
        let Some(parent) = statement.parent() else { return false };
        if parent.is("BlockStatement") {
            break parent;
        }
        if is_function(parent) {
            return false;
        }
        statement = parent;
    };
    let siblings = block.nodes("body");
    let Some(index) = siblings.iter().position(|sibling| *sibling == statement) else {
        return false;
    };
    for sibling in siblings[..index]
        .iter()
        .rev()
        .filter(|sibling| sibling.is("IfStatement"))
    {
        let Some(null) = sibling
            .node("test")
            .and_then(|test| null_branch(resolver, test, identity))
        else {
            continue;
        };
        let set = if null == Branch::Alternate {
            sibling.node("consequent")
        } else {
            sibling.node("alternate")
        };
        return set.is_some_and(terminates);
    }
    false
}
