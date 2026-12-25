//! `tables/rebuilt-table.mts`: a `Map`, a `Set` or a grouped object that is built again for every item, from a list that
//! stays the same.
mod callers;
mod changes;
mod inputs;
mod reads;

use super::lookup::written::is_short_list;
use super::runs::{eslint_references, method_call_on};
use crate::typescript::rules::repeated_runs::invariance::is_plain_path;
use crate::typescript::rules::repeated_runs::{called_member, is_function, member_name, outer_of, unwrapped};
use crate::typescript::rules::repeated_work::{is_const_declarator, is_global, text_of};
use crate::typescript::rules::security_values::variable_of;
use crate::typescript::rules::support::declared::Module;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;

const KEPT_BY_KEY: &[&str] = &["Map", "Set"];
const GROUPING: &[&str] = &["Map.groupBy", "Object.fromEntries", "Object.groupBy"];
const ITEM_STEPS: &[&str] = &[
    "entries", "filter", "flatMap", "keys", "map", "slice", "toSorted", "values",
];
const SEARCHES: &[&str] = &["get", "has"];

pub struct Rebuilt {
    pub table: String,
    pub list: String,
}

/// The kind of table a node builds, and what it is built from.
fn build<'v>(scopes: &Scopes<'_, 'v>, text: &str, node: Node<'v>) -> Option<(String, Node<'v>)> {
    if !(node.is("NewExpression") || node.is("CallExpression")) {
        return None;
    }
    let builds = if node.is("NewExpression") {
        KEPT_BY_KEY
    } else {
        GROUPING
    };
    let callee = unwrapped(node.node("callee")?);
    let name = Some(text_of(text, callee)).filter(|name| builds.contains(name))?;
    let named = if callee.is("MemberExpression") {
        callee.node("object")?
    } else {
        callee
    };
    let given = node.list("arguments").first().copied().flatten()?;
    let known = named.is("Identifier") && is_global(scopes, named);
    known.then(|| {
        (
            if node.is("NewExpression") {
                format!("new {name}")
            } else {
                name.to_string()
            },
            given,
        )
    })
}

/// The list under the steps that read, filter or map its items.
fn walked_list(given: Node) -> Option<Node> {
    let mut list = unwrapped(given);
    loop {
        list = match list.kind() {
            "ArrayExpression" => {
                let elements = list.list("elements");
                let [Some(only)] = elements.as_slice() else { return None };
                unwrapped(only.node("argument").filter(|_| only.is("SpreadElement"))?)
            }
            "CallExpression" => {
                let member = called_member(list)
                    .filter(|member| ITEM_STEPS.contains(&member_name(*member).unwrap_or_default().as_str()))?;
                let object = unwrapped(member.node("object")?);
                let of_object = object.is("Identifier") && object.name().as_deref() == Some("Object");
                if of_object {
                    unwrapped(list.list("arguments").first().copied().flatten()?)
                } else {
                    object
                }
            }
            _ => return Some(list).filter(|list| is_plain_path(*list)),
        };
    }
}

fn is_search(node: Node) -> bool {
    let called = method_call_on(node)
        .filter(|used| used.call.is_some())
        .and_then(|used| used.name);
    called.is_some_and(|name| SEARCHES.contains(&name.as_str())) || is_keyed_read(node)
}

fn is_keyed_read(node: Node) -> bool {
    let outer = outer_of(node);
    let member = outer.parent().filter(|member| {
        member.is("MemberExpression") && member.flag("computed") && member.node("object") == Some(outer)
    });
    member.is_some_and(|member| !super::lookup::read_only::is_assignment_target(member))
}

/// Whether the table is only searched: one that grows, or that is handed on, is state of its own.
fn is_only_searched<'v>(scopes: &Scopes<'_, 'v>, node: Node<'v>) -> bool {
    let Some(holder) = outer_of(node).parent().filter(|holder| holder.is("VariableDeclarator")) else {
        return is_search(node);
    };
    let symbol = holder
        .node("id")
        .filter(|id| id.is("Identifier") && is_const_declarator(holder))
        .and_then(|id| variable_of(scopes, id));
    let references = symbol
        .map(|symbol| eslint_references(scopes, symbol))
        .unwrap_or_default();
    let mut reads = references
        .into_iter()
        .filter(|reference| Some(reference.identifier) != holder.node("id"))
        .peekable();
    reads.peek().is_some() && reads.all(|reference| is_search(reference.identifier))
}

/// `rebuiltTable`.
pub fn rebuilt_table<'v>(module: &Module<'_, '_, 'v>, text: &str, node: Node<'v>) -> Option<Rebuilt> {
    let (table, given) = build(module, text, node)?;
    let list = walked_list(given)?;
    if !is_only_searched(module, node) || is_short_list(module, list) {
        return None;
    }
    let repeated = callers::repeats_in_place(module, node, given)
        || node
            .ancestors()
            .find(|ancestor| is_function(*ancestor))
            .is_some_and(|function| callers::is_called_per_item(module, function, given));
    repeated.then(|| Rebuilt {
        table,
        list: text_of(text, list).to_string(),
    })
}
