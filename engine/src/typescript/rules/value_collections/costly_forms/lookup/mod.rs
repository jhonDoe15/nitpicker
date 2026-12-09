//! `keyedLookup`: `find`, `filter` or `some` on a list by one key, repeated for every item.
pub mod read_only;
pub mod receivers;

use super::runs::{equality_sides, references_name, repeated_role, returned_expression, single_parameter, Role};
use super::scans::fixed::{is_index_parameter, only_fixed_repeats, reads_element};
use crate::typescript::rules::repeated_runs::{member_chain, member_name, unwrapped};
use crate::typescript::rules::repeated_work::text_of;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use read_only::is_dedupe_comparison;
use receivers::receiver_boundary;

const LOOKUPS: &[&str] = &["filter", "find", "findIndex", "findLast", "findLastIndex", "some"];

pub struct Lookup {
    pub group: bool,
    pub name: String,
    pub method: String,
    pub key: String,
}

fn key_path(node: Node, parameter: &str) -> Option<String> {
    let chain = member_chain(node);
    let root = *chain.last()?;
    if chain.len() < 2 || !root.is("Identifier") || root.name().as_deref() != Some(parameter) {
        return None;
    }
    let keys: Option<Vec<String>> = chain[..chain.len() - 1].iter().rev().map(|member| member_name(*member)).collect();
    keys.map(|keys| keys.join("."))
}

fn is_constant_value(node: Node) -> bool {
    let value = unwrapped(node);
    value.is("Literal") || (value.is("TemplateLiteral") && value.list("expressions").is_empty())
}

fn lookup_key(callback: Node) -> Option<(String, Node)> {
    let parameter = single_parameter(Some(callback))?;
    let (left, right) = equality_sides(returned_expression(Some(callback)))?;
    let candidates = [(key_path(left, &parameter), right), (key_path(right, &parameter), left)];
    let (key, other) = candidates.into_iter().find(|(key, other)| key.is_some() && !references_name(*other, &parameter))?;
    if is_constant_value(other) { None } else { key.map(|key| (key, other)) }
}

/// `keyedLookup`.
pub fn keyed_lookup<'v>(scopes: &Scopes<'_, 'v>, text: &str, call: Node<'v>) -> Option<Lookup> {
    let callee = unwrapped(call.node("callee")?);
    if !callee.is("MemberExpression") {
        return None;
    }
    let method = member_name(callee).filter(|method| LOOKUPS.contains(&method.as_str()))?;
    let arguments = call.list("arguments");
    let argument = arguments.first().copied().flatten()?;
    if arguments.len() != 1 {
        return None;
    }
    let (key, compared) = lookup_key(argument)?;
    let receiver = unwrapped(callee.node("object")?);
    let boundary = receiver_boundary(scopes, receiver)?;
    let role = repeated_role(call, boundary, false)?;
    if role == Role::Handler
        || is_dedupe_comparison(call, &mut |identifier| is_index_parameter(scopes, identifier))
        || (method == "filter" && (only_fixed_repeats(call, boundary) || !reads_element(scopes, compared, call)))
    {
        return None;
    }
    Some(Lookup { group: method == "filter", name: text_of(text, receiver).to_string(), method, key })
}
