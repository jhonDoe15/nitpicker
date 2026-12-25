//! `sites.mts`: the collections a combinator or loop starts a callback for, with the callback each one runs.
use super::limited::flushed::FlushCheck;
use crate::typescript::rules::fan_out::io::Worker;
use crate::typescript::rules::fan_out::io::worker_of;
use crate::typescript::rules::fan_out::resolve::{Env, member_name, skipped, static_key};
use crate::typescript::rules::runtime::processes::resolve::references_of;
use crate::typescript::rules::runtime::walk::walk;
use crate::typescript::rules::support::view::Node;

const COMBINATORS: [&str; 2] = ["all", "allSettled"];
const MAPPERS: [&str; 2] = ["map", "flatMap"];
const SIZES: [&str; 2] = ["length", "size"];
const MAX_DEPTH: usize = 4;

/// `Site`: a collection and the worker that runs for each of its elements.
#[derive(Clone, Copy)]
pub struct Site<'v> {
    pub collection: Node<'v>,
    pub worker: Worker<'v>,
}

fn is_global_promise<'v>(env: &Env<'_, '_, 'v>, node: Node<'v>) -> bool {
    let target = env.resolve_constant(Some(skipped(node))).map(skipped);
    target.is_some_and(|target| {
        target.is("Identifier") && target.name().as_deref() == Some("Promise") && env.undeclared(target, "Promise")
    })
}

/// `combinatorName`: `Promise.all` or `Promise.allSettled` of the global `Promise`.
pub fn combinator_name<'v>(env: &Env<'_, '_, 'v>, call: Node<'v>) -> Option<String> {
    let callee = skipped(call.node("callee")?);
    if !callee.is("MemberExpression") {
        return None;
    }
    let name = member_name(callee).filter(|name| COMBINATORS.contains(&name.as_str()))?;
    is_global_promise(env, callee.node("object")?).then(|| format!("Promise.{name}"))
}

fn reads_size(node: &Node) -> bool {
    node.is("MemberExpression") && member_name(*node).is_some_and(|name| SIZES.contains(&name.as_str()))
}

/// `isCapped`: `Math.min(LIMIT, list.length)`.
fn is_capped(size: Node) -> bool {
    let smallest = size
        .node("callee")
        .filter(|callee| size.is("CallExpression") && callee.is("MemberExpression"))
        .and_then(member_name);
    let sized = |most: Node| walk(most, |_| false).iter().any(reads_size);
    smallest.as_deref() == Some("min") && size.nodes("arguments").into_iter().any(|most| !sized(most))
}

fn size_owner<'v>(env: &Env<'_, '_, 'v>, node: Node<'v>) -> Option<Node<'v>> {
    let target = skipped(env.resolve_constant(Some(skipped(node)))?);
    let member = walk(target, |_| false)
        .into_iter()
        .find(reads_size)
        .filter(|_| !is_capped(target))?;
    member.node("object").map(skipped)
}

fn length_of(object: Option<Node>) -> Option<Node> {
    let target = skipped(object?);
    let properties = if target.is("ObjectExpression") {
        target.nodes("properties")
    } else {
        Vec::new()
    };
    let property = properties
        .into_iter()
        .find(|property| property.is("Property") && static_key(*property).as_deref() == Some("length"))?;
    property.node("value")
}

fn mapped<'v>(env: &Env<'_, '_, 'v>, call: Node<'v>) -> Vec<Site<'v>> {
    let Some(callee) = call
        .node("callee")
        .map(skipped)
        .filter(|callee| callee.is("MemberExpression"))
    else {
        return Vec::new();
    };
    let arguments = call.nodes("arguments");
    let worker = worker_of(env, arguments.first().copied());
    let name = member_name(callee).unwrap_or_default();
    let (Some(object), Some(owner)) = (callee.node("object"), callee.node("object").map(skipped)) else {
        return Vec::new();
    };
    if let Some(worker) = worker.filter(|_| MAPPERS.contains(&name.as_str())) {
        return vec![Site {
            collection: object,
            worker,
        }];
    }
    let is_from = owner.is("Identifier") && owner.name().as_deref() == Some("Array") && name == "from";
    let Some(from_worker) = is_from.then(|| worker_of(env, arguments.get(1).copied())).flatten() else {
        return Vec::new();
    };
    let sized = length_of(arguments.first().copied()).and_then(|length| size_owner(env, length));
    sized
        .or(arguments.first().copied())
        .map(|collection| Site {
            collection,
            worker: from_worker,
        })
        .into_iter()
        .collect()
}

fn counted_collection<'v>(env: &Env<'_, '_, 'v>, test: Option<Node<'v>>) -> Option<Node<'v>> {
    let test = test
        .filter(|test| test.is("BinaryExpression") && matches!(test.text("operator").as_deref(), Some("<" | "<=")))?;
    size_owner(env, test.node("right")?)
}

/// `loopOf`: the collection of a loop, `Some(None)` for a loop without one.
fn loop_collection<'v>(env: &Env<'_, '_, 'v>, current: Node<'v>) -> Option<Option<Node<'v>>> {
    if current.is("ForOfStatement") || current.is("ForInStatement") {
        return Some(current.node("right"));
    }
    if current.is("ForStatement") {
        return Some(counted_collection(env, current.node("test")));
    }
    let callee = current
        .node("callee")
        .filter(|callee| current.is("CallExpression") && callee.is("MemberExpression"))?;
    (member_name(callee).as_deref() == Some("forEach")).then(|| callee.node("object"))
}

fn enclosing_loop<'v>(env: &Env<'_, '_, 'v>, node: Node<'v>) -> Option<Option<Node<'v>>> {
    for current in node.ancestors() {
        if let Some(found) = loop_collection(env, current) {
            return Some(found);
        }
        if current.kind().contains("Function") && !current.parent().is_some_and(|parent| parent.is("CallExpression")) {
            return None;
        }
    }
    None
}

fn push_call(identifier: Node) -> Option<Node> {
    let member = identifier
        .parent()
        .filter(|member| member.is("MemberExpression") && member_name(*member).as_deref() == Some("push"))?;
    member.parent().filter(|call| call.is("CallExpression"))
}

fn push_site<'v>(env: &Env<'_, '_, 'v>, call: Node<'v>) -> Option<Site<'v>> {
    let collection = enclosing_loop(env, call)??;
    let first = call
        .nodes("arguments")
        .first()
        .copied()
        .filter(|first| !first.is("AwaitExpression"))?;
    let worker = Worker {
        root: call,
        function: None,
        callee: None,
        expression: Some(skipped(first)),
    };
    Some(Site { collection, worker })
}

fn pushed<'v>(env: &Env<'_, '_, 'v>, identifier: Node<'v>) -> Vec<Site<'v>> {
    let Some(name) = identifier.name() else {
        return Vec::new();
    };
    let mut flushes = FlushCheck::of(env);
    let calls = references_of(*env, identifier, &name)
        .into_iter()
        .filter_map(|reference| push_call(reference.identifier).filter(|_| !flushes.is_flushed(reference.identifier)));
    calls.filter_map(|call| push_site(env, call)).collect()
}

fn mapping_step<'v>(env: &Env<'_, '_, 'v>, target: Node<'v>) -> (Vec<Site<'v>>, Vec<Node<'v>>) {
    if target.is("ArrayExpression") {
        let spreads = target
            .list("elements")
            .into_iter()
            .flatten()
            .filter(|element| element.is("SpreadElement"));
        return (
            Vec::new(),
            spreads.filter_map(|spread| spread.node("argument")).collect(),
        );
    }
    if target.is("CallExpression") {
        return (mapped(env, target), Vec::new());
    }
    if !target.is("Identifier") {
        return (Vec::new(), Vec::new());
    }
    let Some(resolved) = env.resolve_constant(Some(target)) else {
        return (Vec::new(), Vec::new());
    };
    let empty = resolved.is("ArrayExpression") && resolved.list("elements").is_empty();
    if resolved == target || empty {
        (pushed(env, target), Vec::new())
    } else {
        (Vec::new(), vec![resolved])
    }
}

/// `mappings`: the sites a collection expression stands for, through constants and spreads.
pub fn mappings<'v>(env: &Env<'_, '_, 'v>, node: Node<'v>) -> Vec<Site<'v>> {
    let mut pending = vec![(node, 0)];
    let mut sites = Vec::new();
    let mut at = 0;
    while at < pending.len() {
        let (node, depth) = pending[at];
        at += 1;
        if depth <= MAX_DEPTH {
            let (found, next) = mapping_step(env, skipped(node));
            sites.extend(found);
            pending.extend(next.into_iter().map(|next| (next, depth + 1)));
        }
    }
    sites
}
