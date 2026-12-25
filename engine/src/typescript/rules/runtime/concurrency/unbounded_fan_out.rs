//! `unbounded-fan-out`: `Promise.all`, `Promise.allSettled` or `pMap` that start a remote call for every element of a
//! collection at once. Ported from `unbounded-fan-out.mts`; the suggestions of the rule are not carried.
use super::project_functions::ProjectFunctions;
use super::report::{Group, Scope, report_sites};
use super::sites::{Site, combinator_name, mappings};
use crate::typescript::rules::Context;
use crate::typescript::rules::fan_out::io::worker_of;
use crate::typescript::rules::fan_out::resolve::Env;
use crate::typescript::rules::support::view::View;

const RULE: &str = "unbounded-fan-out";
const MESSAGE: &str = "{{combinator}} starts {{operation}}{{via}} for every element of `{{collection}}` at once, so a large collection exhausts the {{target}}'s connections or rate limit. Run each call through a limiter created once outside the loop (`const limit = pLimit(8)`, then `limit(() => send(item))`), await fixed-size chunks, or make one batch call when the API has one. An exception fits only when the collection is always small.";

fn groups<'v>(env: &Env<'_, '_, 'v>, scope: &Scope<'_, '_, 'v>, view: &'v View) -> Vec<Group<'v>> {
    let mentions_pmap = env.source.contains("p-map");
    let mut groups = Vec::new();
    for node in view.nodes().filter(|node| node.is("CallExpression")) {
        let arguments = node.nodes("arguments");
        let (combinator, sites): (String, Vec<Site>) = if let Some(combinator) = combinator_name(env, node) {
            (combinator, mappings(env, arguments.first().copied().unwrap_or(node)))
        } else if mentions_pmap && scope.bounds().is_unbounded_pmap(node) {
            let worker = worker_of(env, arguments.get(1).copied());
            let sites = match (worker, arguments.first()) {
                (Some(worker), Some(collection)) => vec![Site {
                    collection: *collection,
                    worker,
                }],
                _ => Vec::new(),
            };
            ("pMap".to_string(), sites)
        } else {
            continue;
        };
        groups.push(Group {
            node,
            message: MESSAGE,
            data: ("combinator", combinator),
            sites,
        });
    }
    groups
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let env = Env {
        scopes,
        source: context.file.text,
    };
    let scope = Scope::new(env, view.program());
    for group in &groups(&env, &scope, view) {
        report_sites(
            context,
            &scope,
            group,
            (&|collection| env.text(collection).to_string(), RULE),
            None,
        );
    }
}

/// The part of the rule that needs types: the calls that a function in another file makes.
pub fn check_other_files(context: &mut Context) {
    let (Some((view, scopes)), Some(types)) = (context.estree, context.types) else {
        return;
    };
    let env = Env {
        scopes,
        source: context.file.text,
    };
    let scope = Scope::new(env, view.program());
    let groups = groups(&env, &scope, view);
    if groups.iter().all(|group| group.sites.is_empty()) {
        return;
    }
    let setting = context.setting(&format!("{RULE}.test-sources")).map(str::to_string);
    let Some(mut calls) = ProjectFunctions::of(types, env, setting.as_deref()) else {
        return;
    };
    let reported = context.findings.len();
    for group in &groups {
        report_sites(
            context,
            &scope,
            group,
            (&|collection| env.text(collection).to_string(), RULE),
            Some(&mut |call, depth| calls.reached(call, depth)),
        );
    }
    if calls.finish() {
        context.findings.truncate(reported);
    }
}
