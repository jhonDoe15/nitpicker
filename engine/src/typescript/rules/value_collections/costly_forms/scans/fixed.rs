//! `fixed-repeats.mts`: whether the repeats around a call run over a fixed list, and whether a value changes per pass.
use super::super::lookup::written::is_short_list;
use super::super::runs::eslint_references;
use crate::typescript::rules::repeated_runs::{Role, callback_role, is_function, outer_of, some_node, unwrapped};
use crate::typescript::rules::repeated_work::first_def;
use crate::typescript::rules::security_values::variable_of;
use crate::typescript::rules::support::declared::Module;
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::{Node, Value};

const FEW_TURNS: f64 = 100.0;
pub const LOOPS: &[&str] = &[
    "ForOfStatement",
    "ForInStatement",
    "ForStatement",
    "WhileStatement",
    "DoWhileStatement",
];

fn has_literal_bound(node: Node) -> bool {
    let Some(test) = node.node("test").filter(|test| test.is("BinaryExpression")) else {
        return false;
    };
    matches!(test.text("operator").as_deref(), Some("<" | "<="))
        && test.node("right").is_some_and(|right| {
            right.is("Literal") && matches!(right.get("value"), Value::Number(number) if number <= FEW_TURNS)
        })
}

pub fn iterates_fixed_list<'v>(module: &Module<'_, '_, 'v>, node: Node<'v>) -> bool {
    if node.is("ForOfStatement") {
        return node.node("right").is_some_and(|list| is_short_list(module, list));
    }
    if node.is("ForStatement") {
        return has_literal_bound(node);
    }
    if !is_function(node) {
        return false;
    }
    let call = outer_of(node).parent().filter(|call| call.is("CallExpression"));
    let callee = call
        .and_then(|call| call.node("callee"))
        .map(unwrapped)
        .filter(|callee| callee.is("MemberExpression"));
    callee
        .and_then(|callee| callee.node("object"))
        .is_some_and(|list| is_short_list(module, list))
}

pub fn repeats(node: Node) -> bool {
    LOOPS.contains(&node.kind()) || (is_function(node) && callback_role(node) == Some(Role::Callback))
}

/// `onlyFixedRepeats`.
pub fn only_fixed_repeats<'v>(module: &Module<'_, '_, 'v>, node: Node<'v>, boundary: Node<'v>) -> bool {
    let repeating: Vec<Node> = node
        .ancestors()
        .filter(|ancestor| !ancestor.contains(boundary) && repeats(*ancestor))
        .collect();
    !repeating.is_empty()
        && repeating
            .into_iter()
            .all(|ancestor| iterates_fixed_list(module, ancestor))
}

fn counts_up_in<'v>(scopes: &Scopes<'_, 'v>, identifier: Node<'v>, owner: Node<'v>) -> bool {
    let Some(symbol) = variable_of(scopes, identifier).filter(|_| LOOPS.contains(&owner.kind())) else {
        return false;
    };
    eslint_references(scopes, symbol).into_iter().any(|reference| {
        let identifier = reference.identifier;
        let counts = identifier.parent().is_some_and(|parent| {
            (parent.is("UpdateExpression") && parent.text("operator").as_deref() == Some("++"))
                || (parent.is("AssignmentExpression")
                    && parent.text("operator").as_deref() == Some("+=")
                    && parent.node("left") == Some(identifier))
        });
        counts && owner.contains(identifier)
    })
}

fn per_pass<'v>(scopes: &Scopes<'_, 'v>, identifier: Node<'v>, owner: Node<'v>) -> bool {
    let Some(definition) = first_def(scopes, identifier) else {
        return false;
    };
    if !owner.contains(definition.name) {
        return counts_up_in(scopes, identifier, owner);
    }
    if definition.kind != DefKind::Parameter || !definition.node.has("params") {
        return true;
    }
    let position = definition
        .node
        .list("params")
        .iter()
        .position(|parameter| *parameter == Some(definition.name));
    position.is_none_or(|position| position < 2)
}

/// `readsElement`: the value reads a name that changes with the pass of the closest repeat.
pub fn reads_element<'v>(scopes: &Scopes<'_, 'v>, value: Node<'v>, node: Node<'v>) -> bool {
    let Some(owner) = node.ancestors().find(|ancestor| repeats(*ancestor)) else {
        return false;
    };
    some_node(value, &mut |child| {
        child.is("Identifier") && per_pass(scopes, child, owner)
    })
}

/// The parameter that is the second of its function: the index of an iteration callback.
pub fn is_index_parameter<'v>(scopes: &Scopes<'_, 'v>, identifier: Node<'v>) -> bool {
    let Some(definition) = first_def(scopes, identifier).filter(|definition| definition.kind == DefKind::Parameter)
    else {
        return false;
    };
    definition.node.has("params") && definition.node.list("params").get(1).copied().flatten() == Some(definition.name)
}
