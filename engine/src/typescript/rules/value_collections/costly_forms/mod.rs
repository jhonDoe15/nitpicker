//! `no-costly-collection-form`: collection forms that have a cheaper equivalent: an array used as a set, a keyed find,
//! filter or membership scan in a loop, and a sort to take one end.
mod array_membership;
pub(crate) mod lookup;
mod matches;
pub(crate) mod runs;
pub(crate) mod scans;
mod sorted_extreme;
mod tables;

use super::fixes::{extreme::extreme_fix, maps::map_fix, sets::set_fix};
use crate::typescript::rules::Context;
use crate::typescript::rules::support::declared::Module;
use crate::typescript::rules::support::fixes::Fixes;
use std::path::Path;

const RULE: &str = "no-costly-collection-form";
const EXCEPTION: &str = "An exception fits only for a list that always stays a handful of items.";

fn array_as_set(name: &str, method: &str) -> String {
    format!(
        "`{name}` is appended to and searched with `{method}`, so every search scans the whole array. Keep it in a `Set`: `add` to append and `has` to test (`[...set]` gives the items back in insertion order). {EXCEPTION}"
    )
}

fn group_in_loop(name: &str, key: &str) -> String {
    format!(
        "`{name}.filter` compares `{key}` against every item, once per iteration, item or event. Group the items once, outside the loop, with `Map.groupBy` on what is compared (for two values, one key made of both, as `JSON.stringify([item.a, item.b])`), and use `get` with `?? []`. {EXCEPTION}"
    )
}

pub(crate) fn scan_in_loop(name: &str, method: &str, value: &str) -> String {
    format!(
        "`{name}.{method}({value})` scans the whole array once per iteration or item, and the array does not change in between. Build a `Set` of its items once, before the loop, and use `has` (for `indexOf`, a `Map` from item to position). The cost matters when both lists can be large. {EXCEPTION}"
    )
}

fn lookup_in_loop(name: &str, method: &str, key: &str) -> String {
    format!(
        "`{name}.{method}` compares `{key}` against every item, once per iteration, item or event. Build a `Map` keyed by `{key}` once, outside the loop or handler, and use `get` (for `some`, a `Set` of keys and `has`). {EXCEPTION}"
    )
}

fn list_as_map(name: &str, key: &str) -> String {
    format!(
        "`{name}` is appended to and searched by `{key}`, so every search scans everything collected so far. Keep the items in a `Map` keyed by `{key}`: `get` to find and `set` to add (`[...map.values()]` gives the items back in insertion order). {EXCEPTION}"
    )
}

fn nested_lookup(name: &str, key: &str) -> String {
    format!(
        "This loop walks all of `{name}` for every element only to find the items whose `{key}` matches. Build a `Map` keyed by `{key}` once, before the outer loop (`Map.groupBy` when several items can match), and use `get`. {EXCEPTION}"
    )
}

fn rebuilt_table(table: &str, list: &str) -> String {
    format!(
        "`{table}` is built again for every item although `{list}` stays the same, so every item walks the whole list. Build it once, before the loop, and pass it to the code that searches it. {EXCEPTION}"
    )
}

fn sort_for_extreme(method: &str) -> String {
    format!(
        "`{method}` sorts the whole array only to take its first or last element. Take the smallest or largest in one pass: `xs.reduce((best, x) => (compare(x, best) < 0 ? x : best))`, or `Math.min`/`Math.max` for a few numbers. {EXCEPTION}"
    )
}

pub fn no_costly_collection_form(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let text = context.file.text;
    let module = Module {
        scopes,
        path: Path::new(context.file.path),
        imported: false,
    };
    let mut found = Vec::new();
    for node in view.nodes() {
        if let Some((name, key)) = matches::nested_lookup::nested_lookup(&module, text, node) {
            found.push((node, nested_lookup(&name, &key), Fixes::default()));
        }
        if let Some(rebuilt) = tables::rebuilt_table(&module, text, node) {
            found.push((node, rebuilt_table(&rebuilt.table, &rebuilt.list), Fixes::default()));
        }
        if node.is("VariableDeclarator") {
            if let Some((identifier, name, method)) = array_membership::array_membership(scopes, node) {
                found.push((
                    identifier,
                    array_as_set(&name, &method),
                    Fixes::suggesting("useSet", set_fix(context, node)),
                ));
            }
        } else if node.is("CallExpression") {
            if let Some((name, key)) = matches::list_as_map::list_as_map(&module, text, node) {
                found.push((node, list_as_map(&name, &key), Fixes::default()));
                continue;
            }
            let lookup = lookup::keyed_lookup(&module, text, node);
            if let Some(lookup) = lookup.as_ref().filter(|lookup| lookup.group) {
                found.push((node, group_in_loop(&lookup.name, &lookup.key), Fixes::default()));
            } else if let Some(message) = lookup
                .is_none()
                .then(|| scans::membership_scan(&module, text, node))
                .flatten()
            {
                found.push((node, message, Fixes::default()));
            } else if let Some(lookup) = lookup {
                found.push((
                    node,
                    lookup_in_loop(&lookup.name, &lookup.method, &lookup.key),
                    Fixes::suggesting("useMap", map_fix(context, node)),
                ));
            } else if let Some(method) = sorted_extreme::sorted_extreme(scopes, node) {
                let fixes = Fixes::suggesting("useReduce", extreme_fix(context, node));
                found.push((node, sort_for_extreme(&method), fixes));
            }
        }
    }
    for (node, message, fixes) in found {
        context.report_fixing(RULE, (node.start(), Some(node.end())), message, &fixes);
    }
}
