//! `unbounded-fan-out`: `Promise.all`, `Promise.allSettled` or `pMap` that start a remote call for every element of a
//! collection at once. Ported from `unbounded-fan-out.mts`; the suggestions of the rule are not carried.
use super::report::{report_sites, Group, Scope};
use super::sites::{combinator_name, mappings, Site};
use crate::typescript::rules::fan_out::io::worker_of;
use crate::typescript::rules::fan_out::resolve::Env;
use crate::typescript::rules::Context;

const RULE: &str = "unbounded-fan-out";
const MESSAGE: &str = "{{combinator}} starts {{operation}}{{via}} for every element of `{{collection}}` at once, so a large collection exhausts the {{target}}'s connections or rate limit. Run each call through a limiter created once outside the loop (`const limit = pLimit(8)`, then `limit(() => send(item))`), await fixed-size chunks, or make one batch call when the API has one. An exception fits only when the collection is always small.";

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let source = context.file.text;
    let env = Env { scopes, source };
    let scope = Scope::new(env, view.program());
    let mentions_pmap = source.contains("p-map");
    let mut groups = Vec::new();
    for node in view.nodes().filter(|node| node.is("CallExpression")) {
        let arguments = node.nodes("arguments");
        let (combinator, sites): (String, Vec<Site>) = if let Some(combinator) = combinator_name(&env, node) {
            (combinator, mappings(&env, arguments.first().copied().unwrap_or(node)))
        } else if mentions_pmap && scope.bounds().is_unbounded_pmap(node) {
            let worker = worker_of(&env, arguments.get(1).copied());
            let sites = match (worker, arguments.first()) {
                (Some(worker), Some(collection)) => vec![Site { collection: *collection, worker }],
                _ => Vec::new(),
            };
            ("pMap".to_string(), sites)
        } else {
            continue;
        };
        groups.push(Group { node, message: MESSAGE, data: ("combinator", combinator), sites });
    }
    for group in &groups {
        report_sites(context, &scope, group, |collection| env.text(collection).to_string(), RULE);
    }
}
