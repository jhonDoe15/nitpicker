//! `pattern-guards.mts`: whether a glob call really compiles on every pass: not behind a cache, not on a pass that
//! always leaves, and not where other calls could change the pattern.
use crate::typescript::rules::repeated_runs::invariance::{Repeat, RepeatKind};
use crate::typescript::rules::repeated_runs::{member_name, some_node};
use crate::typescript::rules::repeated_work::{plain, reads_only_fixed};
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;

const CACHE_READS: &[&str] = &["get", "has"];
const LEAVES: &[&str] = &["BreakStatement", "ReturnStatement", "ThrowStatement"];
const LOOPS: &[&str] = &[
    "DoWhileStatement",
    "ForInStatement",
    "ForOfStatement",
    "ForStatement",
    "WhileStatement",
];

fn calls_elsewhere(call: Node, boundary: Node) -> bool {
    some_node(boundary, &mut |node| {
        (node.is("CallExpression") || node.is("NewExpression"))
            && node != call
            && !call.contains(node)
            && node.node("callee").map(plain) != Some(call)
    })
}

fn reads_cache(test: Node) -> bool {
    some_node(test, &mut |node| {
        node.is("CallExpression")
            && node
                .node("callee")
                .and_then(|callee| member_name(plain(callee)))
                .is_some_and(|name| CACHE_READS.contains(&name.as_str()))
    })
}

fn cached(call: Node, boundary: Node) -> bool {
    let mut child = call;
    for ancestor in call.ancestors() {
        if ancestor == boundary {
            return false;
        }
        let setter = ancestor.is("CallExpression")
            && ancestor
                .node("callee")
                .and_then(|callee| member_name(plain(callee)))
                .as_deref()
                == Some("set");
        let test = if ancestor.has("test") {
            ancestor.node("test")
        } else {
            ancestor.node("left")
        };
        let guarded = matches!(
            ancestor.kind(),
            "IfStatement" | "ConditionalExpression" | "LogicalExpression"
        ) && test != Some(child)
            && test.is_some_and(reads_cache);
        if setter || guarded {
            return true;
        }
        child = ancestor;
    }
    false
}

fn leaves_on_first_pass(repeat: Repeat) -> bool {
    let node = repeat.node;
    if repeat.kind != RepeatKind::Loop || !LOOPS.contains(&node.kind()) {
        return false;
    }
    let Some(body) = node.node("body") else { return false };
    let last = if body.is("BlockStatement") {
        body.nodes("body").last().copied()
    } else {
        Some(body)
    };
    last.is_some_and(|last| LEAVES.contains(&last.kind()))
}

/// `compiledEachPass`.
pub fn compiled_each_pass(scopes: &Scopes, call: Node, pattern: Node, repeat: Repeat) -> bool {
    (reads_only_fixed(scopes, pattern, true) || !calls_elsewhere(call, repeat.node))
        && !cached(call, repeat.node)
        && !leaves_on_first_pass(repeat)
}
