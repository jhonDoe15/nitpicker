//! `keyedLookup`: `find`, `filter` or `some` on a list by one key, repeated for every item.
pub mod field;
pub mod read_only;
pub mod receivers;
pub mod written;

use super::matches::comparison::{Comparison, callback_comparison, item_of};
use super::matches::lodash::lodash_lookup;
use super::runs::eslint_references;
use super::scans::fixed::{is_index_parameter, reads_element};
use super::scans::moving::{Search, moves_meanwhile};
use super::scans::repetition::is_repeated;
use crate::typescript::rules::repeated_runs::{called_member, is_function, member_name, outer_of, unwrapped};
use crate::typescript::rules::repeated_work::{first_def, text_of};
use crate::typescript::rules::security_values::variable_of;
use crate::typescript::rules::support::declared::Module;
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

fn is_walked<'v>(scopes: &Scopes<'_, 'v>, text: &str, index: Node<'v>, list: Node<'v>, compared: &[Node<'v>]) -> bool {
    let Some(function) = first_def(scopes, index)
        .map(|definition| definition.node)
        .filter(|node| is_function(*node))
    else {
        return false;
    };
    let Some(call) = function.parent().filter(|call| call.is("CallExpression")) else {
        return false;
    };
    let searched = text_of(text, list);
    let params = function.list("params");
    let receiver = called_member(call).and_then(|callee| callee.node("object"));
    let walks = receiver
        .into_iter()
        .chain(params.get(2).copied().flatten())
        .any(|node| text_of(text, node) == searched);
    let item = item_of(params.first().copied().flatten());
    walks && item.is_some_and(|item| compared.iter().all(|value| item.is_used_by(*value)))
}

pub fn is_dedupe<'v>(
    scopes: &Scopes<'_, 'v>,
    text: &str,
    call: Node<'v>,
    list: Node<'v>,
    compared: &[Node<'v>],
) -> bool {
    std::iter::once(call).chain(reads_of_holder(scopes, call)).any(|node| {
        is_dedupe_comparison(node, &mut |identifier| {
            is_index_parameter(scopes, identifier) && is_walked(scopes, text, identifier, list, compared)
        })
    })
}

fn reads_of_holder<'v>(scopes: &Scopes<'_, 'v>, call: Node<'v>) -> Vec<Node<'v>> {
    let declarator = outer_of(call).parent().filter(|parent| parent.is("VariableDeclarator"));
    let symbol = declarator
        .and_then(|declarator| declarator.node("id"))
        .and_then(|id| variable_of(scopes, id));
    let references = symbol
        .map(|symbol| eslint_references(scopes, symbol))
        .unwrap_or_default();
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
    let [Some(argument)] = arguments.as_slice() else {
        return None;
    };
    Some((
        unwrapped(callee.node("object")?),
        method,
        callback_comparison(*argument)?,
    ))
}

/// `keyedLookup`.
pub fn keyed_lookup<'v>(module: &Module<'_, '_, 'v>, text: &str, call: Node<'v>) -> Option<Lookup> {
    let (list, method, comparison) = lookup_call(module, call)?;
    let source = source_of(module, text, list)?;
    if !is_repeated(module, call, source.boundary)
        || is_dedupe(module, text, call, list, &comparison.compared)
        || moves_meanwhile(
            module,
            text,
            &Search {
                node: call,
                boundary: source.boundary,
                list,
                method: &method,
            },
            &comparison,
        )
        || (method == "filter"
            && !comparison
                .compared
                .iter()
                .any(|compared| reads_element(module, *compared, call)))
    {
        return None;
    }
    Some(Lookup {
        group: method == "filter",
        name: source.name,
        method,
        key: comparison.keys.join(" and "),
    })
}
