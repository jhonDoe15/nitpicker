//! Which unordered pages need no order: the rows are only counted, there is one row, or the batch is used up.
mod counted;
mod filters;
mod keys;
mod named_options;
mod one_row;
mod sites;
mod tables;
mod used_up;

pub use counted::only_counted_text;
pub use named_options::named_options;

use crate::typescript::rules::queries::chains::{QueryChain, Step, chain_steps};
use crate::typescript::rules::queries::libraries::QueryScope;
use crate::typescript::rules::queries::order::relations::relation_keys;
use crate::typescript::rules::security_values::{static_key, string_value, unwrapped};
use crate::typescript::rules::support::scope::{Reference, Scopes};
use crate::typescript::rules::support::view::{Node, Value};
use filters::Filtered;
use std::path::Path;
use used_up::Page;

const PAGE_STEPS: [&str; 4] = ["limit", "offset", "take", "skip"];
const POSITIONS: [&str; 3] = ["offset", "skip", "cursor"];
const SIZES: [&str; 2] = ["limit", "take"];
const GROUP_STEPS: [&str; 2] = ["selectDistinctOn", "distinctOn"];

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
    let Some(variable) = scopes.variable_named(identifier) else {
        return Vec::new();
    };
    let declared: Vec<Node> = scopes
        .defs(variable)
        .into_iter()
        .map(|definition| definition.name)
        .collect();
    scopes
        .references_with_types(variable)
        .into_iter()
        .filter(|reference| !(reference.write && declared.contains(&reference.identifier)))
        .collect()
}

/// `limitOf`: also none for a query that keeps one row of each group, because all groups are not all rows.
fn limit_of<'s>(steps: &[Step<'s>]) -> Option<Node<'s>> {
    if steps.iter().any(|step| named(step, &GROUP_STEPS)) {
        return None;
    }
    let sizes: Vec<&Step> = steps.iter().filter(|step| named(step, &SIZES)).collect();
    let [only] = sizes.as_slice() else { return None };
    first_argument(only.call)
}

fn is_one(node: Option<Node>) -> bool {
    node.map(unwrapped)
        .is_some_and(|value| value.is("Literal") && value.get("value") == Value::Number(1.0))
}

/// `isSingleRow`: the one page step is `limit(1)` or `take(1)`.
pub fn is_single_row(steps: &[Step]) -> bool {
    let pages: Vec<&Step> = steps.iter().filter(|step| is_page_step(step)).collect();
    let [only] = pages.as_slice() else { return false };
    named(only, &SIZES) && is_one(first_argument(only.call))
}

/// `isOrderFreeChain`.
pub fn is_order_free_chain<'s>(
    scope: &QueryScope<'_, '_, 's>,
    path: &Path,
    chain: &QueryChain<'s>,
    query: Node<'s>,
) -> bool {
    if chain
        .names
        .iter()
        .any(|name| name.as_deref().is_some_and(|name| POSITIONS.contains(&name)))
    {
        return false;
    }
    let page = Page {
        query,
        filtered: Filtered {
            steps: chain.steps.clone(),
            names: chain.names.clone(),
        },
        table: tables::queried_table(&chain.steps, chain.root),
        single: is_single_row(&chain.steps),
    };
    one_row::chain_fixes_row(scope, path, chain)
        || counted::reads_no_order(scope.module.scopes, query, limit_of(&chain.steps))
        || used_up::is_used_up_batch(&scope.module, page)
}

fn option_named<'s>(object: Node<'s>, wanted: &[&str]) -> Option<Node<'s>> {
    let found = object
        .nodes("properties")
        .into_iter()
        .find(|property| static_key(*property).is_some_and(|key| wanted.contains(&key.as_str())))?;
    found.node("value")
}

/// `isOrderFreeFind`.
pub fn is_order_free_find<'s>(scope: &QueryScope<'_, '_, 's>, path: &Path, call: Node<'s>, options: Node<'s>) -> bool {
    if option_named(options, &POSITIONS).is_some() {
        return false;
    }
    let size = option_named(options, &SIZES);
    let single = is_one(size);
    let steps: Vec<Step> = chain_steps(call).steps.pop().into_iter().collect();
    let table = steps.first().and_then(|step| tables::table_name(Some(step.object)));
    let filtered = Filtered {
        names: steps.iter().map(|step| step.name.clone()).collect(),
        steps,
    };
    one_row::options_fix_row(scope, path, option_named(options, &["where"]), None)
        || counted::reads_no_order(
            scope.module.scopes,
            call,
            size.filter(|_| option_named(options, &["distinct"]).is_none()),
        )
        || used_up::is_used_up_batch(
            &scope.module,
            Page {
                query: call,
                filtered,
                table,
                single,
            },
        )
}

/// `isOneRelatedRow`: a relation that a find call loads has one row at most for each parent row.
pub fn is_one_related_row<'s>(
    scope: &QueryScope<'_, '_, 's>,
    path: &Path,
    call: Node<'s>,
    (names, options): (&[String], Node<'s>),
) -> bool {
    if option_named(options, &POSITIONS).is_some() {
        return false;
    }
    let model = chain_steps(call)
        .steps
        .last()
        .and_then(|step| tables::table_name(Some(step.object)));
    let keys = model.and_then(|model| relation_keys(path, &model, names));
    one_row::options_fix_row(scope, path, option_named(options, &["where"]), keys.as_ref())
}

fn is_text_in(node: Option<Node>, texts: &[&str]) -> bool {
    string_value(node.map(unwrapped)).is_some_and(|text| texts.contains(&text.as_str()))
}
