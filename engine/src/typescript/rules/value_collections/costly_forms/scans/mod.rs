//! `membershipScan`: `includes` or `indexOf` on a list derived once, repeated for every item.
pub mod fixed;
pub mod later_reads;

use super::lookup::read_only::is_dedupe_comparison;
use super::lookup::receivers::receiver_boundary;
use super::runs::{repeated_role, Role};
use crate::typescript::rules::repeated_runs::{is_function, member_name, unwrapped};
use crate::typescript::rules::repeated_work::{first_def, text_of};
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::Node;
use fixed::{is_index_parameter, only_fixed_repeats, reads_element};

const DERIVING_STEPS: &[&str] = &["filter", "flatMap", "map"];

fn is_derived_list(init: Node) -> bool {
    let value = unwrapped(init);
    if value.is("ArrayExpression") {
        let elements = value.list("elements");
        return !elements.is_empty() && elements.iter().all(|element| element.is_some_and(|element| element.is("SpreadElement")));
    }
    if !value.is("CallExpression") {
        return false;
    }
    let callee = value.node("callee").map(unwrapped);
    let callback = value.list("arguments").first().copied().flatten();
    callee.is_some_and(|callee| callee.is("MemberExpression") && DERIVING_STEPS.contains(&member_name(callee).unwrap_or_default().as_str()))
        && callback.is_some_and(is_function)
}

fn is_array_binding<'v>(scopes: &Scopes<'_, 'v>, receiver: Node<'v>) -> bool {
    let definition = first_def(scopes, receiver);
    definition.filter(|definition| definition.kind == DefKind::Variable).and_then(|definition| definition.node.node("init")).is_some_and(is_derived_list)
}

/// The scan's message, when the call scans a derived list that does not change, once per pass.
pub fn membership_scan<'v>(scopes: &Scopes<'_, 'v>, text: &str, call: Node<'v>) -> Option<String> {
    let callee = unwrapped(call.node("callee")?);
    let method = if callee.is("MemberExpression") { member_name(callee)? } else { return None };
    let arguments = call.list("arguments");
    let value = arguments.first().copied().flatten().filter(|value| !value.is("SpreadElement"));
    if !matches!(method.as_str(), "includes" | "indexOf") || arguments.len() != 1 {
        return None;
    }
    let value = value?;
    let receiver = unwrapped(callee.node("object")?);
    if !receiver.is("Identifier") || !is_array_binding(scopes, receiver) {
        return None;
    }
    let boundary = receiver_boundary(scopes, receiver)?;
    let role = repeated_role(call, boundary, false)?;
    if role == Role::Handler
        || only_fixed_repeats(call, boundary)
        || !reads_element(scopes, value, call)
        || is_dedupe_comparison(call, &mut |identifier| is_index_parameter(scopes, identifier))
    {
        return None;
    }
    Some(super::scan_in_loop(&receiver.name()?, &method, text_of(text, value)))
}
