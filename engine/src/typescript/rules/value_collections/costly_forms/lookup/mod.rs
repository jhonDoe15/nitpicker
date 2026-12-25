//! `keyedLookup`: `find`, `filter` or `some` on a list by one key, repeated for every item.
pub mod field;
pub mod read_only;
pub mod receivers;
pub mod written;

use super::matches::comparison::{callback_comparison, Comparison};
use super::matches::lodash::lodash_lookup;
use super::scans::fixed::{is_index_parameter, reads_element};
use super::scans::moving::{moves_meanwhile, Search};
use super::scans::repetition::is_repeated;
use super::runs::eslint_references;
use crate::typescript::rules::security_values::variable_of;
use crate::typescript::rules::repeated_runs::{member_name, outer_of, unwrapped};
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use read_only::is_dedupe_comparison;
use receivers::source_of;

const LOOKUPS: &[&str] = &["filter", "find", "findIndex", "findLast", "findLastIndex", "some"];

pub struct Lookup {
    pub group: bool,
    pub name: String,
    pub method: String,
    pub key: String,
}

pub fn is_dedupe<'v>(scopes: &Scopes<'_, 'v>, call: Node<'v>) -> bool {
    std::iter::once(call)
        .chain(reads_of_holder(scopes, call))
        .any(|node| is_dedupe_comparison(node, &mut |identifier| is_index_parameter(scopes, identifier)))
}

fn reads_of_holder<'v>(scopes: &Scopes<'_, 'v>, call: Node<'v>) -> Vec<Node<'v>> {
    let declarator = outer_of(call).parent().filter(|parent| parent.is("VariableDeclarator"));
    let symbol = declarator.and_then(|declarator| declarator.node("id")).and_then(|id| variable_of(scopes, id));
    let references = symbol.map(|symbol| eslint_references(scopes, symbol)).unwrap_or_default();
    references.into_iter().map(|reference| reference.identifier).collect()
}

fn lookup_call<'v>(scopes: &Scopes<'_, 'v>, call: Node<'v>) -> Option<(Node<'v>, String, Comparison<'v>)> {
    if let Some(lodash) = lodash_lookup(scopes, call) {
        return Some((lodash.list, lodash.method, lodash.comparison));
    }
    let callee = unwrapped(call.node("callee")?);
    if !callee.is("MemberExpression") {
        return None;
    }
    let method = member_name(callee).filter(|method| LOOKUPS.contains(&method.as_str()))?;
    let arguments = call.list("arguments");
    let [Some(argument)] = arguments.as_slice() else { return None };
    Some((unwrapped(callee.node("object")?), method, callback_comparison(*argument)?))
}

/// `keyedLookup`.
pub fn keyed_lookup<'v>(scopes: &Scopes<'_, 'v>, text: &str, call: Node<'v>) -> Option<Lookup> {
    let (list, method, comparison) = lookup_call(scopes, call)?;
    let source = source_of(scopes, text, list)?;
    if !is_repeated(scopes, call, source.boundary)
        || is_dedupe(scopes, call)
        || moves_meanwhile(scopes, &Search { node: call, boundary: source.boundary, list, method: &method }, &comparison)
        || (method == "filter" && !comparison.compared.iter().any(|compared| reads_element(scopes, *compared, call)))
    {
        return None;
    }
    Some(Lookup { group: method == "filter", name: source.name, method, key: comparison.keys.join(" and ") })
}
