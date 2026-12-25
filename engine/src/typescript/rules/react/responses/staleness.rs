//! Which conditions can tell an old answer from the newest one.
use super::flow::{Run, Values, is_inside, is_reassigned, variables_in};
use crate::typescript::rules::react::{own_nodes, string_of};
use crate::typescript::rules::security_values::variable_of;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use regex::Regex;
use std::borrow::Cow;
use std::sync::LazyLock;

static PENDING: LazyLock<Regex> = LazyLock::new(|| {
    let words = "loading|pending|busy|fetching|searching|submitting|waiting|progress|flight|running|locked";
    Regex::new(&format!("(?i){words}")).expect("pattern")
});
const PURE: [&str; 5] = ["Array", "Boolean", "Number", "Object", "String"];

/// What a branch asks.
pub fn test_of(node: Node) -> Option<Node> {
    match node.kind() {
        "IfStatement" | "ConditionalExpression" => node.node("test"),
        "LogicalExpression" => node.node("left"),
        "SwitchStatement" => node.node("discriminant"),
        _ => None,
    }
}

/// An `if` that ends the function.
pub fn leaves(node: Node) -> bool {
    let kept = node.node("consequent").filter(|_| node.is("IfStatement"));
    kept.is_some_and(|kept| {
        own_nodes(kept)
            .iter()
            .any(|each| each.is("ReturnStatement") || each.is("ThrowStatement"))
    })
}

/// Whether the condition asks if a request is running, by the names and texts in it.
pub fn is_pending(test: Node) -> bool {
    test.descendants().into_iter().any(|node| {
        let name = if node.is("Identifier") {
            node.name().map(Cow::into_owned)
        } else {
            string_of(node)
        };
        name.is_some_and(|name| PENDING.is_match(&name))
    })
}

/// `await turn`: the request waits for something started before.
fn waits_for_turn(node: Node) -> bool {
    node.is("AwaitExpression") && node.node("argument").is_some_and(|argument| argument.is("Identifier"))
}

/// Whether the call may wait for the request before it: it runs only while nothing is pending, or after a return
/// that asks for more than the text.
pub fn is_held_back(scopes: &Scopes, run: &Run, at: Node) -> bool {
    own_nodes(run.function).into_iter().any(|node| {
        let is_before = node.start() < at.start();
        if is_before && waits_for_turn(node) {
            return true;
        }
        let leaves = leaves(node);
        let Some(test) = test_of(node).filter(|_| node.contains(at) || (is_before && leaves)) else {
            return false;
        };
        let asked = variables_in(scopes, test)
            .into_iter()
            .filter(|variable| !run.text.contains(variable));
        let mut others = asked.filter(|each| is_reassigned(scopes, *each) || (leaves && is_inside(scopes, *each)));
        is_pending(test) || others.next().is_some()
    })
}

fn root_of(node: Node) -> Node {
    let inner = match node.kind() {
        "MemberExpression" => node.node("object"),
        "CallExpression" | "NewExpression" => node.node("callee"),
        "ChainExpression" | "TSNonNullExpression" => node.node("expression"),
        _ => None,
    };
    inner.map_or(node, root_of)
}

/// Whether the node reads a member of, or calls, something that is not the answer.
fn reads_kept(scopes: &Scopes, node: Node, answer: &Values) -> bool {
    let root = root_of(node);
    if root == node {
        return false;
    }
    let Some(name) = root.name().filter(|_| root.is("Identifier")) else {
        return root.is("ThisExpression");
    };
    match variable_of(scopes, root).filter(|variable| !scopes.defs(*variable).is_empty()) {
        Some(variable) => !answer.contains(&variable),
        None => !PURE.contains(&&*name),
    }
}

/// Whether the condition can answer differently once a newer request has started. Names a render or a call fixed
/// cannot: only a variable assigned again or filled after the request, or a member or call of something else than
/// the answer.
pub fn may_have_changed(scopes: &Scopes, test: Node, answer: &Values, read: Node) -> bool {
    let is_later = variables_in(scopes, test)
        .into_iter()
        .filter(|variable| !answer.contains(variable))
        .any(|variable| {
            let is_late = |name: Node| name.start() > read.start() && !test.contains(name);
            is_reassigned(scopes, variable) || scopes.defs(variable).iter().any(|each| is_late(each.name))
        });
    is_later || own_nodes(test).into_iter().any(|node| reads_kept(scopes, node, answer))
}
