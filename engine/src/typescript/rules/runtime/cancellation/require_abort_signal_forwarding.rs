//! `require-abort-signal-forwarding`: an endless loop that awaits and never reads the abort signal in scope, and an
//! awaited call that takes a signal and does not get the one in scope. Ported from `loop-check.mts` and
//! `forwarding-check.mts`.
use super::signals::{Signal, references_of, signals_in_scope};
use crate::typescript::rules::Context;
use crate::typescript::rules::fan_out::resolve::Env;
use crate::typescript::rules::runtime::walk::{name_of, walk};
use crate::typescript::rules::security_values::{defs, is_true};
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::Node;
use regex::Regex;
use std::collections::HashSet;
use std::sync::LazyLock;

const RULE: &str = "require-abort-signal-forwarding";
const FUNCTIONS: &[&str] = &["FunctionDeclaration", "FunctionExpression", "ArrowFunctionExpression"];
const ABORT_LISTENERS: &[&str] = &["addEventListener", "onabort", "addListener"];
static SIGNAL_TEXT: LazyLock<Regex> = LazyLock::new(|| Regex::new("(?i)signal|abort").expect("signal text"));
const MAX_HOPS: usize = 3;

fn message(name: &str) -> String {
    format!(
        "This endless loop awaits but never reads the AbortSignal `{name}` in scope, so it keeps running after cancellation. Pass the signal to the awaited calls, or test `{name}.aborted` in the loop condition (or call `{name}.throwIfAborted()`)."
    )
}

fn not_forwarded(callee: &str, parameter: &str) -> String {
    format!(
        "This function has an AbortSignal, but `{callee}` accepts one (`{parameter}`) and does not get it, so the work goes on after cancellation. Pass the signal on: `{callee}(..., {{ signal }})`. An exception fits only when the call must finish even after cancellation."
    )
}

/// The awaited calls that take a signal and do not get one. Types are asked for only in a file that names a signal.
fn unforwarded<'v>(env: Env<'_, '_, 'v>, node: Node<'v>) -> Option<(u32, u32, String)> {
    let argument = node.node("argument")?;
    let call = if argument.is("ChainExpression") {
        argument.node("expression")?
    } else {
        argument
    };
    if !call.is("CallExpression") || signals_in_scope(env.scopes, node).is_empty() {
        return None;
    }
    let parameter = env.scopes.ask(|types| types.unforwarded_signal(call))?;
    Some((
        call.start(),
        call.end(),
        not_forwarded(env.text(call.node("callee")?), &parameter),
    ))
}

fn is_endless(node: Node) -> bool {
    let test = node.node("test");
    if node.is("ForStatement") {
        test.is_none_or(is_true)
    } else {
        test.is_some_and(is_true)
    }
}

fn own_code(root: Node) -> Vec<Node> {
    walk(root, |node| FUNCTIONS.contains(&node.kind()))
}

fn awaits_directly(body: Node) -> bool {
    own_code(body)
        .into_iter()
        .any(|node| node.is("AwaitExpression") || (node.is("ForOfStatement") && node.flag("await")))
}

fn listens_for_abort<'v>(env: Env<'_, '_, 'v>, anchor: Node<'v>, signal: &Signal) -> bool {
    references_of(env, anchor, signal).iter().any(|reference| {
        let identifier = reference.identifier;
        let Some(member) = identifier.parent().filter(|member| member.is("MemberExpression")) else {
            return false;
        };
        member.node("object") == Some(identifier)
            && ABORT_LISTENERS.contains(&name_of(member.node("property")).unwrap_or_default().as_str())
    })
}

fn value_identifiers(root: Node) -> Vec<Node> {
    walk(root, |_| false)
        .into_iter()
        .filter(|node| {
            node.is("Identifier")
                && !node.parent().is_some_and(|parent| {
                    parent.is("MemberExpression") && parent.node("property") == Some(*node) && !parent.flag("computed")
                })
        })
        .collect()
}

fn initializers<'v>(scopes: &Scopes<'_, 'v>, identifiers: &[Node<'v>]) -> Vec<Node<'v>> {
    identifiers
        .iter()
        .filter_map(|identifier| {
            let definitions = defs(scopes, *identifier);
            let first = definitions
                .first()
                .filter(|definition| definition.kind == DefKind::Variable)?;
            first.node.node("init")
        })
        .collect()
}

fn derives_from_signal<'v>(scopes: &Scopes<'_, 'v>, node: Node<'v>, names: &HashSet<&str>) -> bool {
    let mut pending = vec![(node, 0usize)];
    let mut index = 0;
    while index < pending.len() {
        let (current, hops) = pending[index];
        index += 1;
        let identifiers = value_identifiers(current);
        if identifiers
            .iter()
            .any(|identifier| identifier.name().is_some_and(|name| names.contains(name.as_ref())))
        {
            return true;
        }
        if hops < MAX_HOPS {
            pending.extend(
                initializers(scopes, &identifiers)
                    .into_iter()
                    .map(|init| (init, hops + 1)),
            );
        }
    }
    false
}

fn reacts_to_abort<'v>(env: Env<'_, '_, 'v>, lp: Node<'v>, candidates: &[Signal]) -> bool {
    if candidates.iter().any(|signal| listens_for_abort(env, lp, signal)) {
        return true;
    }
    let names: HashSet<&str> = candidates.iter().map(|signal| signal.name.as_str()).collect();
    let Some(body) = lp.node("body") else { return false };
    own_code(body)
        .into_iter()
        .filter(|node| node.is("AwaitExpression"))
        .filter_map(|node| node.node("argument"))
        .any(|value| derives_from_signal(env.scopes, value, &names))
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let env = Env {
        scopes,
        source: context.file.text,
    };
    let mut found = Vec::new();
    if SIGNAL_TEXT.is_match(context.file.text) {
        found.extend(
            view.nodes()
                .filter(|node| node.is("AwaitExpression"))
                .filter_map(|node| unforwarded(env, node)),
        );
    }
    for lp in view
        .nodes()
        .filter(|node| matches!(node.kind(), "WhileStatement" | "DoWhileStatement" | "ForStatement"))
    {
        if !is_endless(lp) || !lp.node("body").is_some_and(awaits_directly) {
            continue;
        }
        let candidates = signals_in_scope(scopes, lp);
        let Some(first) = candidates.first() else { continue };
        let mentioned = candidates.iter().any(|signal| {
            references_of(env, lp, signal)
                .iter()
                .any(|reference| lp.contains(reference.identifier))
        });
        if !mentioned && !reacts_to_abort(env, lp, &candidates) {
            found.push((lp.start(), lp.end(), message(&first.name)));
        }
    }
    for (start, end, text) in found {
        context.report_range(RULE, start, Some(end), text);
    }
}
