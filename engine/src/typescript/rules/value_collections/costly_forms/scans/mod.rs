//! `membershipScan`: `includes` or `indexOf` on a list derived once, repeated for every item.
pub mod fixed;
pub mod key_writes;
pub mod later_reads;
pub mod moving;
pub mod repetition;

use super::lookup::read_only::is_dedupe_comparison;
use super::lookup::receivers::{Source, source_of, unchanged_boundary};
use super::lookup::written::is_short_list;
use super::runs::returned_expression;
use crate::typescript::rules::repeated_runs::{is_function, member_name, some_node, unwrapped};
use crate::typescript::rules::repeated_work::{first_def, text_of};
use crate::typescript::rules::support::declared::Module;
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::Node;
use fixed::{is_index_parameter, reads_element, repeats};
use repetition::is_repeated;

const DERIVING_STEPS: &[&str] = &["filter", "flatMap", "map"];

fn is_derived_list(init: Node) -> bool {
    let value = unwrapped(init);
    if value.is("ArrayExpression") {
        let elements = value.list("elements");
        return !elements.is_empty()
            && elements
                .iter()
                .all(|element| element.is_some_and(|element| element.is("SpreadElement")));
    }
    if !value.is("CallExpression") {
        return false;
    }
    let callee = value.node("callee").map(unwrapped);
    let callback = value.list("arguments").first().copied().flatten();
    callee.is_some_and(|callee| {
        callee.is("MemberExpression") && DERIVING_STEPS.contains(&member_name(callee).unwrap_or_default().as_str())
    }) && callback.is_some_and(is_function)
}

fn memoized(init: Node) -> Option<Node> {
    let value = unwrapped(init);
    if !value.is("CallExpression") {
        return Some(value);
    }
    let callee = unwrapped(value.node("callee")?);
    let memo = member_name(callee).as_deref() == Some("useMemo")
        || (callee.is("Identifier") && callee.name().as_deref() == Some("useMemo"));
    if memo {
        returned_expression(value.list("arguments").first().copied().flatten())
    } else {
        Some(value)
    }
}

fn is_array_binding<'v>(scopes: &Scopes<'_, 'v>, receiver: Node<'v>) -> bool {
    let definition = first_def(scopes, receiver);
    let init = definition
        .filter(|definition| definition.kind == DefKind::Variable)
        .and_then(|definition| definition.node.node("init"));
    init.and_then(memoized).is_some_and(is_derived_list)
}

fn changes_per_pass<'v>(scopes: &Scopes<'_, 'v>, callback: Node<'v>, call: Node<'v>) -> bool {
    let Some(owner) = call.ancestors().find(|ancestor| repeats(*ancestor)) else {
        return false;
    };
    some_node(callback, &mut |child| {
        let definition = child.is("Identifier").then(|| first_def(scopes, child)).flatten();
        definition.is_some_and(|definition| owner.contains(definition.name) && !callback.contains(definition.name))
    })
}

fn mapped_source<'v>(module: &Module<'_, '_, 'v>, text: &str, mapped: Node<'v>) -> Option<Source<'v>> {
    if !mapped.is("CallExpression") {
        return None;
    }
    let callee = unwrapped(mapped.node("callee")?);
    let callback = mapped
        .list("arguments")
        .first()
        .copied()
        .flatten()
        .filter(|callback| is_function(*callback))?;
    if !callee.is("MemberExpression") || member_name(callee).as_deref() != Some("map") {
        return None;
    }
    let list = callee.node("object")?;
    if is_short_list(module, list) || changes_per_pass(module, callback, mapped) {
        return None;
    }
    let boundary = unchanged_boundary(module, list)?;
    Some(Source {
        boundary,
        name: text_of(text, mapped).to_string(),
    })
}

/// The scan's message, when the call scans a derived list that does not change, once per pass.
pub fn membership_scan<'v>(module: &Module<'_, '_, 'v>, text: &str, call: Node<'v>) -> Option<String> {
    let callee = unwrapped(call.node("callee")?);
    let method = if callee.is("MemberExpression") {
        member_name(callee)?
    } else {
        return None;
    };
    let arguments = call.list("arguments");
    let value = arguments
        .first()
        .copied()
        .flatten()
        .filter(|value| !value.is("SpreadElement"));
    if !matches!(method.as_str(), "includes" | "indexOf") || arguments.len() != 1 {
        return None;
    }
    let value = value?;
    let receiver = unwrapped(callee.node("object")?);
    let source = if receiver.is("Identifier") {
        is_array_binding(module, receiver)
            .then(|| source_of(module, text, receiver))
            .flatten()
    } else {
        mapped_source(module, text, receiver)
    }?;
    if !is_repeated(module, call, source.boundary)
        || !reads_element(module, value, call)
        || is_dedupe_comparison(call, &mut |identifier| is_index_parameter(module, identifier))
    {
        return None;
    }
    Some(super::scan_in_loop(&source.name, &method, text_of(text, value)))
}
