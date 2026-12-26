//! `unbounded-reactive-fan-out`: `mergeMap`, `mergeAll`, `merge` or `forkJoin` that subscribe to a remote call for
//! every element of a collection at once. Ported from `unbounded-reactive-fan-out.mts`, `merge-limit.mts` and
//! `rxjs-calls.mts`.
use super::fixes::reactive::concurrency_limit_fix;
use super::report::{Group, Reporting, Scope, report_sites};
use super::sites::{Site, mappings};
use crate::typescript::rules::Context;
use crate::typescript::rules::fan_out::io::worker_of;
use crate::typescript::rules::fan_out::resolve::{Env, member_name, skipped};
use crate::typescript::rules::lookups::rxjs::Rxjs;
use crate::typescript::rules::support::view::{Node, Value};
use std::borrow::Cow;

const RULE: &str = "unbounded-reactive-fan-out";
const OPERATOR: &str = "`{{operator}}` without a concurrency argument subscribes to {{operation}}{{via}} for every element of `{{collection}}` at once, so a large collection exhausts the {{target}}'s connections or rate limit. Pass a concurrency limit (`mergeMap((item) => load(item), 8)`), use `concatMap` for one call at a time, or `bufferCount(20)` and make one batch call per chunk. An exception fits only when the collection is always small.";
const MERGE: &str = "`merge` subscribes to {{operation}}{{via}} for every element of `{{collection}}` at once, so a large collection exhausts the {{target}}'s connections or rate limit. Pass a concurrency limit as the last argument (`merge(...items.map((item) => load(item)), 8)`), or make one batch call when the API has one. An exception fits only when the collection is always small.";
const FORK_JOIN: &str = "`forkJoin` subscribes to {{operation}}{{via}} for every element of `{{collection}}` at once, so a large collection exhausts the {{target}}'s connections or rate limit. Bound it with `from(items).pipe(mergeMap((item, index) => load(item).pipe(last(), map((value) => [index, value])), 8), toArray())` and sort the pairs by index to keep the input order. That form differs from `forkJoin`: an empty collection emits `[]` where `forkJoin([])` completes without a value, and a source that emits nothing errors in `last()` where `forkJoin` completes without a value. Or make one batch call when the API has one. An exception fits only when the collection is always small.";
const OPERATORS: [&str; 2] = ["mergeMap", "flatMap"];

struct Check<'e, 's, 'a, 'v> {
    env: &'e Env<'s, 'a, 'v>,
    rxjs: Rxjs<'e, 's, 'a, 'v>,
}

fn is_scheduler_name(name: &str) -> bool {
    name.ends_with("Scheduler") || name.ends_with("scheduler")
}

impl<'v> Check<'_, '_, '_, 'v> {
    fn is_limit_argument(&self, node: Node<'v>) -> bool {
        if self.rxjs.is_unlimited(node) {
            return false;
        }
        let target = skipped(node);
        if target.is("Literal") {
            return matches!(target.get("value"), Value::Number(_));
        }
        if let Some(typed) = self.env.scopes.ask(|types| types.is_concurrency_limit(target)) {
            return typed;
        }
        let name = if target.is("Identifier") {
            target.name().map(Cow::into_owned)
        } else if target.is("MemberExpression") {
            member_name(target)
        } else {
            None
        };
        name.is_none_or(|name| !is_scheduler_name(&name))
    }

    fn mapped_before(&self, call: Node<'v>, collection: Node<'v>) -> Vec<Site<'v>> {
        let Some(pipe) = call.parent().filter(|pipe| pipe.is("CallExpression")) else {
            return Vec::new();
        };
        let operators = pipe.nodes("arguments");
        let previous = operators
            .iter()
            .position(|operator| *operator == call)
            .and_then(|at| at.checked_sub(1))
            .map(|at| operators[at]);
        let map = previous.filter(|previous| {
            previous.is("CallExpression")
                && previous
                    .node("callee")
                    .and_then(|callee| self.rxjs.name(callee))
                    .as_deref()
                    == Some("map")
        });
        let worker = map.and_then(|map| worker_of(self.env, map.nodes("arguments").first().copied()));
        worker.map(|worker| Site { collection, worker }).into_iter().collect()
    }

    fn has_no_limit(&self, call: Node<'v>) -> bool {
        let arguments = call.nodes("arguments");
        match arguments.first() {
            None => true,
            Some(limit) => arguments.len() == 1 && self.rxjs.is_unlimited(*limit) && !self.rxjs.is_selector(*limit),
        }
    }

    fn operator_sites(&self, call: Node<'v>, name: &str) -> Vec<Site<'v>> {
        if name == "mergeAll" {
            let source = if self.has_no_limit(call) {
                self.rxjs.pipe_source(call)
            } else {
                None
            };
            return match source {
                None => Vec::new(),
                Some(source) => mappings(self.env, source)
                    .into_iter()
                    .chain(self.mapped_before(call, source))
                    .collect(),
            };
        }
        let arguments = call.nodes("arguments");
        let limit = arguments
            .iter()
            .skip(1)
            .find(|argument| !self.rxjs.is_unlimited(**argument));
        let worker = if limit.is_none() {
            worker_of(self.env, arguments.first().copied())
        } else {
            None
        };
        let collection = worker.and_then(|_| self.rxjs.pipe_source(call));
        match (worker, collection) {
            (Some(worker), Some(collection)) => vec![Site { collection, worker }],
            _ => Vec::new(),
        }
    }

    fn last_limits(&self, name: &str, arguments: &[Node<'v>]) -> bool {
        let last = arguments.last().filter(|last| !last.is("SpreadElement"));
        name == "merge" && arguments.len() > 1 && last.is_some_and(|last| self.is_limit_argument(*last))
    }

    fn combinator_sites(&self, call: Node<'v>, name: &str) -> Vec<Site<'v>> {
        let arguments = call.nodes("arguments");
        if self.last_limits(name, &arguments) {
            return Vec::new();
        }
        let target = |argument: Node<'v>| {
            if argument.is("SpreadElement") {
                argument.node("argument")
            } else {
                Some(argument)
            }
        };
        arguments
            .into_iter()
            .filter_map(target)
            .flat_map(|argument| mappings(self.env, argument))
            .collect()
    }

    fn group(&self, call: Node<'v>) -> Option<(&'static str, String, Vec<Site<'v>>)> {
        let name = call
            .node("callee")
            .and_then(|callee| self.rxjs.name(callee))
            .unwrap_or_default();
        if OPERATORS.contains(&name.as_str()) || name == "mergeAll" {
            let sites = self.operator_sites(call, &name);
            return Some((OPERATOR, name, sites));
        }
        let message = match name.as_str() {
            "forkJoin" => FORK_JOIN,
            "merge" => MERGE,
            _ => return None,
        };
        let sites = self.combinator_sites(call, &name);
        Some((message, name, sites))
    }
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let source = context.file.text;
    if !source.contains("rxjs") {
        return;
    }
    let env = Env { scopes, source };
    let scope = Scope::new(env, view.program());
    let check = Check {
        env: &env,
        rxjs: Rxjs {
            env: &env,
            types: context.types,
        },
    };
    let reporting = Reporting {
        rule: RULE,
        text_of: &|collection| env.text(skipped(collection)).to_string(),
        fixes_of: &|context, group| concurrency_limit_fix(context, &check.rxjs, (group.node, &group.data.1)),
    };
    for node in view.nodes().filter(|node| node.is("CallExpression")) {
        let Some((message, operator, sites)) = check.group(node) else {
            continue;
        };
        if sites.is_empty() {
            continue;
        }
        let group = Group {
            node,
            message,
            data: ("operator", operator),
            sites,
        };
        report_sites(context, &scope, &group, &reporting, None);
    }
}
