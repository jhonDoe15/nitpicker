//! `no-cleanup-skipped-on-failure`: cleanup that stops at the first failed release, so later releases and the state
//! reset are skipped. Ported from `no-cleanup-skipped-on-failure.mts`.
use super::functions::is_cleanup_function;
use super::steps::{first_release, later_step, release_call};
use crate::typescript::rules::Context;
use crate::typescript::rules::runtime::walk::name_of;
use crate::typescript::rules::support::nodes::{is_function, unwrap_expression};
use crate::typescript::rules::support::view::Node;

const RULE: &str = "no-cleanup-skipped-on-failure";
const EXCEPTION_ROUTE: &str = " An exception fits only when a failed release should abort the remaining ones.";
const MAX_NAMED: usize = 3;
const PARALLEL: &str = "Promise.all over releases rejects at the first failure and the other releases are no longer awaited, so their errors are lost. Use Promise.allSettled and rethrow the first failure.";

fn limited_list(items: &[String], limit: usize) -> String {
    let shown = items.iter().take(limit).cloned().collect::<Vec<_>>().join(", ");
    if items.len() > limit {
        format!("{shown} and {} more", items.len() - limit)
    } else {
        shown
    }
}

fn promise_all(call: Node) -> bool {
    call.node("callee").is_some_and(|callee| {
        callee.is("MemberExpression")
            && name_of(callee.node("object")).as_deref() == Some("Promise")
            && name_of(callee.node("property")).as_deref() == Some("all")
    })
}

fn mapped_release(argument: Node) -> bool {
    let call = unwrap_expression(argument);
    let Some(callee) = call
        .node("callee")
        .filter(|callee| call.is("CallExpression") && callee.is("MemberExpression"))
    else {
        return false;
    };
    if name_of(callee.node("property")).as_deref() != Some("map") {
        return false;
    }
    let callback = call
        .list("arguments")
        .first()
        .copied()
        .flatten()
        .filter(|callback| is_function(*callback));
    let Some(body) = callback.and_then(|callback| callback.node("body")) else {
        return false;
    };
    if body.is("BlockStatement") {
        body.nodes("body").iter().any(|statement| {
            statement.is("ReturnStatement")
                && statement
                    .node("argument")
                    .is_some_and(|value| release_call(value).is_some())
        })
    } else {
        release_call(body).is_some()
    }
}

fn releases_all(call: Node) -> bool {
    let Some(argument) = call.list("arguments").first().copied().flatten() else {
        return false;
    };
    if argument.is("ArrayExpression") {
        return argument
            .nodes("elements")
            .into_iter()
            .filter(|item| release_call(*item).is_some())
            .count()
            > 1;
    }
    mapped_release(argument)
}

fn in_cleanup(node: Node) -> bool {
    node.ancestors()
        .find(|ancestor| is_function(*ancestor))
        .is_some_and(is_cleanup_function)
}

fn sequential(block: Node, text: &dyn Fn(Node) -> String) -> Option<(u32, u32, String)> {
    if !in_cleanup(block) {
        return None;
    }
    let body = block.nodes("body");
    let index = (0..body.len()).find(|position| {
        first_release(body[*position]).is_some()
            && body[position + 1..]
                .iter()
                .any(|later| later_step(*later, text).is_some())
    })?;
    let first = body[index];
    let release = first_release(first)?;
    let skipped: Vec<String> = body[index + 1..]
        .iter()
        .filter_map(|later| later_step(*later, text))
        .collect();
    let message = format!(
        "{}() can reject, so {} never run. Release with Promise.allSettled and rethrow the first failure, or reset state in try {{ ... }} finally {{ ... }}.{EXCEPTION_ROUTE}",
        text(release.node("callee")?),
        limited_list(&skipped, MAX_NAMED)
    );
    Some((first.start(), first.end(), message))
}

pub fn check(context: &mut Context) {
    let Some((view, _)) = context.estree else { return };
    let file = context.file;
    let text = |node: Node| file.slice(node.start(), node.end()).to_string();
    let mut found = Vec::new();
    for node in view.nodes() {
        match node.kind() {
            "BlockStatement" => found.extend(sequential(node, &text)),
            "CallExpression" if promise_all(node) && in_cleanup(node) && releases_all(node) => {
                found.push((node.start(), node.end(), format!("{PARALLEL}{EXCEPTION_ROUTE}")));
            }
            _ => {}
        }
    }
    for (start, end, message) in found {
        context.report_range(RULE, start, Some(end), message);
    }
}
