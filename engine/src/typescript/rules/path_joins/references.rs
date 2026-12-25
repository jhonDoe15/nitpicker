//! What the path-join rule asks of a variable's references, counted the way the ESLint scope manager makes them:
//! an initialized declaration and each default value write the name, `init` writes at a definition.
use crate::typescript::rules::security_values::leaves::{assigned_writes, declared_writes};
use crate::typescript::rules::support::scope::{DefKind, Reference, Scopes};
use crate::typescript::rules::support::view::{Node, Value};
use oxc_semantic::SymbolId;
use std::borrow::Cow;

/// `variable.references.filter((reference) => reference.isWrite()).length`.
pub fn write_count(scopes: &Scopes, variable: SymbolId) -> usize {
    let definitions = scopes.defs(variable);
    let names: Vec<Node> = definitions.iter().map(|definition| definition.name).collect();
    let declared: usize = definitions
        .iter()
        .filter(|definition| matches!(definition.kind, DefKind::Variable | DefKind::Parameter))
        .map(|definition| declared_writes(definition.name).len())
        .sum();
    let assigned: usize = scopes
        .references(variable)
        .iter()
        .filter(|reference| reference.write && !names.contains(&reference.identifier))
        .map(|reference| {
            let updated = reference
                .identifier
                .ancestors()
                .find(|node| {
                    !matches!(
                        node.kind(),
                        "TSAsExpression" | "TSNonNullExpression" | "TSSatisfiesExpression" | "TSTypeAssertion"
                    )
                })
                .is_some_and(|node| node.is("UpdateExpression"));
            assigned_writes(reference.identifier).len() + usize::from(updated)
        })
        .sum();
    declared + assigned
}

/// `variable.references`, each with whether it is an `init` write at a definition.
pub fn references_of<'s>(scopes: &Scopes<'_, 's>, variable: SymbolId) -> Vec<(Reference<'s>, bool)> {
    let names: Vec<Node> = scopes.defs(variable).iter().map(|definition| definition.name).collect();
    scopes
        .references_with_types(variable)
        .into_iter()
        .map(|reference| {
            let init = reference.write && names.contains(&reference.identifier);
            (reference, init)
        })
        .collect()
}

fn member_key(member: Node) -> Option<String> {
    let property = member.node("property")?;
    if !member.flag("computed") {
        return property.name().map(Cow::into_owned);
    }
    let text = property.is("Literal") && matches!(property.get("value"), Value::Text(..));
    if text {
        property.text("value").map(Cow::into_owned)
    } else {
        None
    }
}

const ITERATION_METHODS: [&str; 20] = [
    "map",
    "forEach",
    "filter",
    "flatMap",
    "some",
    "every",
    "find",
    "findLast",
    "endsWith",
    "startsWith",
    "includes",
    "isDirectory",
    "isFile",
    "isSymbolicLink",
    "sort",
    "toSorted",
    "slice",
    "reverse",
    "toReversed",
    "then",
];

fn safe_member_reference(member: Node) -> bool {
    let Some(owner) = member.parent() else { return true };
    if owner.is("AssignmentExpression") && owner.node("left") == Some(member) {
        return false;
    }
    if owner.is("UpdateExpression") || owner.is("UnaryExpression") {
        return false;
    }
    if !owner.is("CallExpression") || owner.node("callee") != Some(member) {
        return true;
    }
    member_key(member).is_some_and(|method| ITERATION_METHODS.contains(&method.as_str()))
}

/// `hasUnsafeObjectReferences`: a use other than reading a member, calling an iteration method, `for...of` or
/// `await`.
pub fn has_unsafe_object_references(scopes: &Scopes, variable: SymbolId) -> bool {
    references_of(scopes, variable).into_iter().any(|(reference, init)| {
        if init {
            return false;
        }
        let node = reference.identifier;
        let Some(parent) = node.parent() else { return true };
        if parent.is("MemberExpression") && parent.node("object") == Some(node) {
            return !safe_member_reference(parent);
        }
        !parent.is("ForOfStatement") && !parent.is("AwaitExpression")
    })
}

pub fn is_only_iterated(scopes: &Scopes, variable: SymbolId) -> bool {
    references_of(scopes, variable)
        .into_iter()
        .all(|(reference, init)| init || is_iteration(reference.identifier))
}

fn is_iteration(node: Node) -> bool {
    let Some(parent) = node.parent() else { return false };
    if parent.is("ForOfStatement") {
        return parent.node("right") == Some(node);
    }
    let method = parent.is("MemberExpression") && parent.node("object") == Some(node) && !parent.flag("computed");
    let called = parent
        .parent()
        .is_some_and(|call| call.is("CallExpression") && call.node("callee") == Some(parent));
    let name = parent.node("property").and_then(|property| property.name());
    method && called && name.is_some_and(|name| ITERATION_METHODS.contains(&name.as_ref()))
}
