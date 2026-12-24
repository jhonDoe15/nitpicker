//! Which unordered pages need no order: the rows are only counted, there is one row, or the batch is used up.
mod counted;
mod named_options;
mod one_id;
mod tables;
mod used_up;

pub use counted::only_counted_text;
pub use named_options::named_options;

use crate::typescript::rules::queries::chains::{QueryChain, Step};
use crate::typescript::rules::queries::libraries::QueryScope;
use crate::typescript::rules::security_values::{static_key, string_value, unwrapped};
use crate::typescript::rules::support::scope::{Reference, Scopes};
use crate::typescript::rules::support::view::{Node, Value};

const PAGE_STEPS: [&str; 4] = ["limit", "offset", "take", "skip"];
const POSITIONS: [&str; 3] = ["offset", "skip", "cursor"];
const SIZES: [&str; 2] = ["limit", "take"];

pub(super) fn named(step: &Step, names: &[&str]) -> bool {
    step.name.as_deref().is_some_and(|name| names.contains(&name))
}

pub(super) fn is_page_step(step: &Step) -> bool {
    named(step, &PAGE_STEPS)
}

fn first_argument(call: Node) -> Option<Node> {
    call.nodes("arguments").first().copied()
}

/// The references of the variable a name declares, its declaration left out.
fn later_references<'s>(scopes: &Scopes<'_, 's>, identifier: Node<'s>) -> Vec<Reference<'s>> {
    let Some(variable) = scopes.variable_named(identifier) else { return Vec::new() };
    let declared: Vec<Node> = scopes.defs(variable).into_iter().map(|definition| definition.name).collect();
    scopes.references_with_types(variable).into_iter().filter(|reference| !(reference.write && declared.contains(&reference.identifier))).collect()
}

fn is_one(node: Option<Node>) -> bool {
    node.map(unwrapped).is_some_and(|value| value.is("Literal") && value.get("value") == Value::Number(1.0))
}

/// `isSingleRow`: the one page step is `limit(1)` or `take(1)`.
pub fn is_single_row(steps: &[Step]) -> bool {
    let pages: Vec<&Step> = steps.iter().filter(|step| is_page_step(step)).collect();
    let [only] = pages.as_slice() else { return false };
    named(only, &SIZES) && is_one(first_argument(only.call))
}

/// `isOrderFreeChain`.
pub fn is_order_free_chain<'s>(scope: &QueryScope<'_, '_, 's>, chain: &QueryChain<'s>, query: Node<'s>) -> bool {
    if chain.names.iter().any(|name| name.as_deref().is_some_and(|name| POSITIONS.contains(&name))) {
        return false;
    }
    (is_single_row(&chain.steps) && one_id::chain_fixes_id(&scope.module, chain))
        || counted::only_counted(scope.module.scopes, query)
        || used_up::is_used_up_batch(&scope.module, query, tables::queried_table(&chain.steps, chain.root))
}

fn option_named<'s>(object: Node<'s>, wanted: &[&str]) -> Option<Node<'s>> {
    let found = object.nodes("properties").into_iter().find(|property| static_key(*property).is_some_and(|key| wanted.contains(&key.as_str())))?;
    found.node("value")
}

/// `isOrderFreeFind`.
pub fn is_order_free_find<'s>(scope: &QueryScope<'_, '_, 's>, call: Node<'s>, options: Node<'s>) -> bool {
    if option_named(options, &POSITIONS).is_some() {
        return false;
    }
    let single = is_one(option_named(options, &SIZES));
    let callee = call.node("callee").map(unwrapped).filter(|callee| callee.is("MemberExpression"));
    let table = callee.and_then(|callee| tables::table_name(callee.node("object")));
    (single && one_id::options_fix_id(&scope.module, option_named(options, &["where"])))
        || counted::only_counted(scope.module.scopes, call)
        || used_up::is_used_up_batch(&scope.module, call, table)
}

fn is_text_in(node: Option<Node>, texts: &[&str]) -> bool {
    string_value(node.map(unwrapped)).is_some_and(|text| texts.contains(&text.as_str()))
}
