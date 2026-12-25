//! `later-reads.mts`: whether a sorted array is read again, which makes the sort needed.
use super::super::runs::eslint_references;
use crate::typescript::rules::repeated_work::first_def;
use crate::typescript::rules::runtime::globals::{arguments_owner, is_built_in, is_built_in_value};
use crate::typescript::rules::security_values::variable_of;
use crate::typescript::rules::support::nodes::{enclosing_function, is_function};
use crate::typescript::rules::support::scope::{Reference, Scopes};
use crate::typescript::rules::support::view::Node;

const LOOPS: &[&str] = &[
    "ForStatement",
    "ForInStatement",
    "ForOfStatement",
    "WhileStatement",
    "DoWhileStatement",
];

fn loops_around(node: Node) -> Vec<Node> {
    let mut loops = Vec::new();
    for ancestor in node.ancestors() {
        if is_function(ancestor) {
            return loops;
        }
        if LOOPS.contains(&ancestor.kind()) {
            loops.push(ancestor);
        }
    }
    loops
}

fn statement_of(node: Node) -> Option<Node> {
    std::iter::once(node).chain(node.ancestors()).find(|candidate| {
        candidate
            .parent()
            .is_some_and(|parent| parent.is("BlockStatement") || parent.is("Program"))
    })
}

fn plain_assignment_statement(identifier: Node) -> Option<Node> {
    let assignment = identifier.parent().filter(|assignment| {
        assignment.is("AssignmentExpression")
            && assignment.text("operator").as_deref() == Some("=")
            && assignment.node("left") == Some(identifier)
            && assignment
                .parent()
                .is_some_and(|statement| statement.is("ExpressionStatement"))
    })?;
    Some(assignment)
}

fn replaced_before(call: Node, read: &Reference, writes: &[&Reference]) -> bool {
    let statement = statement_of(call);
    writes.iter().any(|write| {
        let Some(assignment) = plain_assignment_statement(write.identifier) else {
            return false;
        };
        let Some(sibling) = assignment.parent() else {
            return false;
        };
        statement.is_some_and(|statement| {
            sibling.parent() == statement.parent()
                && sibling.start() >= statement.end()
                && !sibling.contains(call)
                && read.identifier.start() >= assignment.end()
        })
    })
}

fn runs_after(call: Node, declaration: Option<Node>, read: &Reference) -> bool {
    let repeated = loops_around(call).iter().any(|repeat| {
        repeat.contains(read.identifier) && declaration.is_none_or(|declaration| !repeat.contains(declaration))
    });
    repeated || read.identifier.start() >= call.end()
}

/// `isReadAfterSort`.
pub fn is_read_after_sort<'v>(scopes: &Scopes<'_, 'v>, receiver: Node<'v>, call: Node<'v>) -> bool {
    let Some(symbol) = variable_of(scopes, receiver) else {
        return is_global_read_after(scopes, receiver, call);
    };
    let definitions = scopes.defs(symbol);
    let names: Vec<Node> = definitions.iter().map(|definition| definition.name).collect();
    let references = eslint_references(scopes, symbol);
    let others: Vec<&Reference> = references
        .iter()
        .filter(|reference| !names.contains(&reference.identifier) && reference.identifier != receiver)
        .collect();
    let writes: Vec<&Reference> = others.iter().copied().filter(|reference| reference.write).collect();
    let owner = enclosing_function(call);
    let first = first_def(scopes, receiver);
    let shared = owner != enclosing_function(first.as_ref().map_or(call, |definition| definition.name));
    let declaration = first.map(|definition| definition.node);
    others
        .iter()
        .filter(|reference| reference.read || reference.as_type)
        .any(|read| {
            if shared || enclosing_function(read.identifier) != owner {
                return true;
            }
            runs_after(call, declaration, read) && !replaced_before(call, read, &writes)
        })
}

fn global_reference<'v>(identifier: Node<'v>) -> Reference<'v> {
    let parent = identifier.parent();
    let assigned = parent.filter(|parent| parent.is("AssignmentExpression") && parent.node("left") == Some(identifier));
    let updated = parent.is_some_and(|parent| parent.is("UpdateExpression"));
    let plain = assigned.is_some_and(|assignment| assignment.text("operator").as_deref() == Some("="));
    Reference {
        identifier,
        read: !plain,
        write: assigned.is_some() || updated,
        as_type: false,
    }
}

/// A name a type-only library variable answers: a type reference, `implements` or interface `extends`, not `typeof`.
fn is_type_name(identifier: Node) -> bool {
    let mut current = identifier;
    while let Some(parent) = current
        .parent()
        .filter(|parent| parent.is("TSQualifiedName") && parent.node("left") == Some(current))
    {
        current = parent;
    }
    current.parent().is_some_and(|parent| match parent.kind() {
        "TSTypeReference" => parent.node("typeName") == Some(current),
        "TSClassImplements" | "TSInterfaceHeritage" => parent.node("expression") == Some(current),
        _ => false,
    })
}

fn is_global_read_after<'v>(scopes: &Scopes<'_, 'v>, receiver: Node<'v>, call: Node<'v>) -> bool {
    let Some(name) = receiver.name() else { return true };
    let owner_of_arguments = if name == "arguments" {
        arguments_owner(receiver)
    } else {
        None
    };
    let only_type = owner_of_arguments.is_none() && !is_built_in_value(&name);
    if only_type && !is_built_in(&name) {
        return true;
    }
    let same_owner =
        |identifier: &Node<'v>| owner_of_arguments.is_none() || arguments_owner(*identifier) == owner_of_arguments;
    let references: Vec<Reference> = scopes
        .through(&name)
        .into_iter()
        .filter(|identifier| {
            *identifier != receiver && same_owner(identifier) && (!only_type || is_type_name(*identifier))
        })
        .map(global_reference)
        .collect();
    let writes: Vec<&Reference> = references.iter().filter(|reference| reference.write).collect();
    let owner = enclosing_function(call);
    references.iter().filter(|reference| reference.read).any(|read| {
        enclosing_function(read.identifier) != owner
            || (runs_after(call, None, read) && !replaced_before(call, read, &writes))
    })
}
