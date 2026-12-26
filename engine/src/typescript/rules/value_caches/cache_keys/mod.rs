//! `no-incomplete-cache-key`: a cache or query key that leaves out an input the cached value depends on.
mod entries;
mod memo_calls;
mod memo_keys;
mod query_keys;
mod scope_names;
mod writes;

use crate::typescript::rules::Context;
use crate::typescript::rules::support::nodes::enclosing_function;

const RULE: &str = "no-incomplete-cache-key";

fn backticked(names: &[String]) -> String {
    names
        .iter()
        .map(|name| format!("`{name}`"))
        .collect::<Vec<_>>()
        .join(", ")
}

fn query_message(names: &str) -> String {
    format!(
        "The queryKey does not name {names}, which the queryFn reads, so queries that differ in it share one cache entry and show each other's data. Add {names} to the key array, or move it out of the function if it never changes."
    )
}

fn cache_message(names: &str) -> String {
    format!(
        "The cache key does not use {names}, but the value stored under it depends on it, so calls that differ in it get each other's result. Add {names} to the key, or leave it out of the computation."
    )
}

pub fn no_incomplete_cache_key(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let text = context.file.text;
    let query_library = query_keys::imports_query_library(view.program());
    let mut found = Vec::new();
    let mut stored = Vec::new();
    for node in view.nodes() {
        if node.is("ObjectExpression") && query_library {
            let Some(parts) = query_keys::query_parts(node) else {
                continue;
            };
            let Some(owner) = enclosing_function(node) else {
                continue;
            };
            let names = query_keys::missing_query_inputs(scopes, &parts, owner);
            if !names.is_empty() {
                found.push((parts.key, query_message(&backticked(&names))));
            }
        } else if node.is("VariableDeclarator") && node.node("id").is_some_and(|id| id.is("Identifier")) {
            for missing in memo_keys::missing_inputs(scopes, view, text, node)
                .into_iter()
                .filter(|missing| !stored.contains(&missing.call))
                .collect::<Vec<_>>()
            {
                stored.push(missing.call);
                found.push((missing.call, cache_message(&backticked(&missing.names))));
            }
        }
    }
    for (node, message) in found {
        context.report_range(RULE, node.start(), Some(node.end()), message);
    }
}
