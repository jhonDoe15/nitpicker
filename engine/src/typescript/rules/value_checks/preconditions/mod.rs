//! `no-mismatched-precondition-message`: a check on one value whose error message names another value in scope.
mod names;
mod operands;
mod scope;

use crate::typescript::rules::Context;
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::Node;
use names::{head_word, normalized, words_of};
use operands::{asserted_operand, checked_operand, message_of, operand_names, thrown_message, unwrapped};
use std::borrow::Cow;

const RULE: &str = "no-mismatched-precondition-message";

struct Precondition<'v> {
    checked: Option<Node<'v>>,
    message: Option<String>,
    at: Node<'v>,
}

fn mentions(root: Option<Node>, name: &str) -> bool {
    let Some(root) = root else { return false };
    std::iter::once(root)
        .chain(root.subtree())
        .any(|node| node.is("Identifier") && node.name().as_deref() == Some(name))
}

fn is_derived_from(scopes: &Scopes, at: Node, checked: &str, named: &str) -> bool {
    let Some(definition) = scopes
        .variable_by_name(checked, at.start())
        .and_then(|symbol| scopes.defs(symbol).into_iter().next())
    else {
        return false;
    };
    definition.kind == DefKind::Variable && mentions(definition.node.node("init"), named)
}

fn mismatch(scopes: &Scopes, precondition: &Precondition) -> Option<(String, String)> {
    let names = precondition.checked.map_or_default(operand_names);
    let message = precondition.message.as_deref()?;
    let named = scope::named_in_scope(scopes, precondition.at, message)?;
    let checked: Vec<&str> = names
        .iter()
        .filter(|name| *name != "this")
        .map(String::as_str)
        .collect();
    let subject = checked.first()?;
    let words: Vec<String> = words_of(message).iter().map(|word| normalized(word)).collect();
    let mentioned = names
        .iter()
        .any(|name| name != "this" && words.contains(&normalized(name)));
    let redundant = mentioned || is_derived_from(scopes, precondition.at, subject, &named);
    let describing = names.iter().any(|name| head_word(name) == head_word(&named));
    let known = names.iter().any(|name| normalized(name) == normalized(&named));
    if redundant || describing || known {
        return None;
    }
    Some((checked.join("."), named))
}

fn assertion_name(callee: Node) -> Option<String> {
    if callee.is("Identifier") {
        return callee.name().map(Cow::into_owned);
    }
    let object = callee.node("object")?;
    let property = callee.node("property")?;
    (callee.is("MemberExpression")
        && object.is("Identifier")
        && property.is("Identifier")
        && object.name().as_deref() == Some("assert")
        && property.name().as_deref() == Some("ok"))
    .then(|| "assert".to_string())
}

pub fn no_mismatched_precondition_message(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let mut found: Vec<(u32, u32, String)> = Vec::new();
    for node in view.nodes() {
        let precondition = if node.is("IfStatement") {
            if node.get("alternate") != crate::typescript::rules::support::view::Value::Null {
                continue;
            }
            let checked = node.node("test").and_then(checked_operand);
            Precondition {
                checked,
                message: node.node("consequent").and_then(thrown_message),
                at: node,
            }
        } else if node.is("CallExpression") {
            let Some(callee) = node.node("callee") else { continue };
            let Some(name) = assertion_name(unwrapped(callee)) else {
                continue;
            };
            let arguments = node.list("arguments");
            let Some(Some(test)) = arguments.first().copied() else {
                continue;
            };
            if name != "assert" && name != "invariant" {
                continue;
            }
            Precondition {
                checked: asserted_operand(test),
                message: message_of(arguments.get(1).copied().flatten()),
                at: node,
            }
        } else {
            continue;
        };
        if let Some((checked, named)) = mismatch(scopes, &precondition) {
            found.push((node.start(), node.end(), format!(
                "The check is on `{checked}` but its message names `{named}`, so a failure points at the wrong value. Check `{named}`, or change the message to name `{checked}`."
            )));
        }
    }
    for (start, end, message) in found {
        context.report_range(RULE, start, Some(end), message);
    }
}
