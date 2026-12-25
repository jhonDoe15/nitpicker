//! `arrayMembership`: an array that is appended to and searched, where a `Set` fits.
use super::runs::{
    MethodUse, equality_sides, method_call_on, number_value, references_name, repeated_role, returned_expression,
    single_parameter,
};
use crate::typescript::rules::repeated_runs::{outer_of, unwrapped};
use crate::typescript::rules::repeated_work::first_def;
use crate::typescript::rules::security_values::variable_of;
use crate::typescript::rules::support::scope::{Reference, Scopes};
use crate::typescript::rules::support::view::Node;

#[derive(PartialEq, Eq)]
enum Use {
    Append,
    Neutral,
    Positional,
    Test,
}

const APPENDS: &[&str] = &["push", "unshift"];
const POSITIONAL: &[&str] = &[
    "at",
    "copyWithin",
    "fill",
    "findIndex",
    "findLastIndex",
    "lastIndexOf",
    "pop",
    "reverse",
    "shift",
    "sort",
    "splice",
    "toSpliced",
    "with",
];
const PRESENCE_OPERATORS: &[&str] = &["===", "!==", "==", "!=", "<", ">=", ">", "<="];

fn is_array_literal(init: Option<Node>) -> bool {
    let Some(value) = init.map(unwrapped) else { return false };
    if value.is("ArrayExpression") {
        return true;
    }
    value.is("NewExpression")
        && value
            .node("callee")
            .is_some_and(|callee| callee.is("Identifier") && callee.name().as_deref() == Some("Array"))
        && value.list("arguments").is_empty()
}

fn is_presence_test(call: Node) -> bool {
    let outer = outer_of(call);
    let Some(comparison) = outer.parent().filter(|comparison| comparison.is("BinaryExpression")) else {
        return false;
    };
    if !PRESENCE_OPERATORS.contains(&comparison.text("operator").unwrap_or_default().as_ref()) {
        return false;
    }
    let other = if comparison.node("left") == Some(outer) {
        comparison.node("right")
    } else {
        comparison.node("left")
    };
    matches!(number_value(other), Some(value) if value == -1.0 || value == 0.0)
}

fn is_identity_callback(function: Option<Node>) -> bool {
    let name = single_parameter(function);
    let sides = name
        .as_ref()
        .and_then(|_| equality_sides(returned_expression(function)));
    let (Some(name), Some((left, right))) = (name, sides) else {
        return false;
    };
    let (own, other) = (unwrapped(left), unwrapped(right));
    (own.is("Identifier") && own.name().as_deref() == Some(name.as_str()) && !references_name(other, &name))
        || (other.is("Identifier") && other.name().as_deref() == Some(name.as_str()) && !references_name(own, &name))
}

fn is_spread_append(reference: &Reference, name: &str) -> bool {
    let Some(assignment) = reference
        .identifier
        .parent()
        .filter(|assignment| assignment.is("AssignmentExpression"))
    else {
        return false;
    };
    if assignment.node("left") != Some(reference.identifier) {
        return false;
    }
    let Some(value) = assignment
        .node("right")
        .map(unwrapped)
        .filter(|value| value.is("ArrayExpression"))
    else {
        return false;
    };
    let elements = value.list("elements");
    elements.len() > 1
        && elements.iter().flatten().any(|element| {
            element.is("SpreadElement")
                && element
                    .node("argument")
                    .is_some_and(|argument| argument.is("Identifier") && argument.name().as_deref() == Some(name))
        })
}

fn member_use(method: &MethodUse) -> Use {
    let name = method.name.as_deref();
    if let Some(member) = method.member {
        return if member.flag("computed") && name.is_none() {
            Use::Positional
        } else {
            Use::Neutral
        };
    }
    let Some(name) = name else { return Use::Neutral };
    if APPENDS.contains(&name) {
        return Use::Append;
    }
    if POSITIONAL.contains(&name) {
        return Use::Positional;
    }
    let call = method.call;
    let first = call.and_then(|call| call.list("arguments").first().copied().flatten());
    if name == "includes" || (name == "some" && is_identity_callback(first)) {
        return Use::Test;
    }
    if name == "indexOf" {
        return if call.is_some_and(is_presence_test) {
            Use::Test
        } else {
            Use::Positional
        };
    }
    Use::Neutral
}

fn use_of(reference: &Reference, name: &str) -> Use {
    if reference.write {
        return if is_spread_append(reference, name) {
            Use::Append
        } else {
            Use::Neutral
        };
    }
    method_call_on(reference.identifier).map_or(Use::Neutral, |method| member_use(&method))
}

/// The name read in the test, the array's name and the method that tests.
pub fn array_membership<'v>(scopes: &Scopes<'_, 'v>, declarator: Node<'v>) -> Option<(Node<'v>, String, String)> {
    let id = declarator.node("id").filter(|id| id.is("Identifier"))?;
    if !is_array_literal(declarator.node("init")) {
        return None;
    }
    let name = id.name()?.into_owned();
    let definition = first_def(scopes, id)?;
    let declaration = declarator.parent()?;
    if definition.node != declarator
        || declaration
            .parent()
            .is_some_and(|parent| parent.is("ExportNamedDeclaration"))
    {
        return None;
    }
    let symbol = variable_of(scopes, id)?;
    let names: Vec<Node> = scopes.defs(symbol).iter().map(|definition| definition.name).collect();
    let uses: Vec<(Reference, Use)> = scopes
        .references(symbol)
        .into_iter()
        .filter(|reference| !names.contains(&reference.identifier))
        .map(|reference| {
            let used = use_of(&reference, &name);
            (reference, used)
        })
        .collect();
    if uses.iter().any(|(_, used)| *used == Use::Positional) || !uses.iter().any(|(_, used)| *used == Use::Append) {
        return None;
    }
    let (test, _) = uses.iter().find(|(reference, used)| {
        *used == Use::Test && repeated_role(reference.identifier, declaration, true).is_some()
    })?;
    let method = method_call_on(test.identifier)
        .and_then(|method| method.name)
        .unwrap_or_default();
    Some((test.identifier, name, method))
}
