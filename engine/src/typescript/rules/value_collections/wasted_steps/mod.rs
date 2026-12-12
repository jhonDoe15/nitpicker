//! `no-wasted-collection-step`: collection and promise steps that copy for nothing or walk the data twice. Ported from
//! `no-wasted-collection-step.mts`, with the fixes and suggestions the rule offers without type information.
mod array_steps;
mod length_check;
mod promises;
mod spreads;

use crate::typescript::rules::Context;
use crate::typescript::rules::support::fixes::Fixes;
use crate::typescript::rules::repeated_runs::{called_member, member_name, outer_of, unwrapped};
use crate::typescript::rules::support::view::{Node, Value};

pub(super) const RULE: &str = "no-wasted-collection-step";

/// `numberValue`: a number literal, perhaps negated.
pub(super) fn number_value(node: Option<Node>) -> Option<f64> {
    let value = unwrapped(node?);
    let negated = value.is("UnaryExpression") && value.text("operator").as_deref() == Some("-");
    let literal = if negated { unwrapped(value.node("argument")?) } else { value };
    match literal.get("value") {
        Value::Number(number) if literal.is("Literal") => Some(if negated { -number } else { number }),
        _ => None,
    }
}

/// `methodCall`: a call of the named plain method, and its receiver.
pub(super) fn method_call<'v>(node: Node<'v>, name: &str) -> Option<(Node<'v>, Node<'v>)> {
    let call = unwrapped(node);
    if !call.is("CallExpression") {
        return None;
    }
    let member = called_member(call).filter(|member| !member.flag("computed") && member_name(*member).as_deref() == Some(name))?;
    Some((call, unwrapped(member.node("object")?)))
}

pub fn no_wasted_collection_step(context: &mut Context) {
    let Some((view, _)) = context.estree else { return };
    let text = context.file.text;
    let mut found: Vec<(Node, String, Fixes)> = Vec::new();
    for node in view.nodes() {
        match node.kind() {
            "MemberExpression" => found.extend(array_steps::filter_first(node).map(plain)),
            "CallExpression" => {
                found.extend(array_steps::find_as_boolean(node).or_else(|| array_steps::map_flat(node)).map(plain));
                found.extend(promises::steps(context, node));
            }
            "ArrayExpression" => found.extend(spreads::useless_spread(context, node)),
            "SpreadElement" => {
                if node.parent().is_some_and(|parent| parent.is("ObjectExpression")) {
                    found.extend(spreads::fallback_spread(context, node));
                }
            }
            "LogicalExpression" => found.extend(length_check::length_check(node, text).map(plain)),
            _ => {}
        }
    }
    for (node, message, fixes) in found {
        context.report_fixing(RULE, (node.start(), Some(node.end())), message, &fixes);
    }
}

fn plain((node, message): (Node, String)) -> (Node, String, Fixes) {
    (node, message, Fixes::default())
}

pub(super) fn outer(node: Node) -> Node {
    outer_of(node)
}
