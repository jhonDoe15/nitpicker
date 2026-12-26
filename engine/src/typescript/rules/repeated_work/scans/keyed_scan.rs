//! `no-repeated-keyed-scan`: the same scan of a collection read by key, repeated for every element with that key.
//! Ported from `no-repeated-keyed-scan.mts`.
use super::key_loops::{changed_inside, runs_once_per_key};
use super::{is_repeating_key, keyed_read, reads_loop_state};
use crate::typescript::rules::Context;
use crate::typescript::rules::repeated_runs::invariance::open_repeat;
use crate::typescript::rules::repeated_runs::{called_member, is_function, member_name};
use crate::typescript::rules::repeated_work::{code_nodes, text_of};
use crate::typescript::rules::support::view::Node;

const RULE: &str = "no-repeated-keyed-scan";
const SCANS: &[&str] = &["every", "filter", "find", "findIndex", "findLast", "some"];

fn names_in(node: Node) -> Vec<Node> {
    code_nodes(node)
        .into_iter()
        .filter(|child| child.is("Identifier"))
        .collect()
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let text = context.file.text;
    let mut found = Vec::new();
    for call in view.nodes().filter(|node| node.is("CallExpression")) {
        let Some(member) =
            called_member(call).filter(|member| SCANS.contains(&member_name(*member).unwrap_or_default().as_str()))
        else {
            continue;
        };
        let Some(predicate) = call
            .list("arguments")
            .first()
            .copied()
            .flatten()
            .filter(|predicate| is_function(*predicate))
        else {
            continue;
        };
        let Some(repeat) = open_repeat(call) else { continue };
        let Some(object) = member.node("object") else { continue };
        let Some(read) = keyed_read(scopes, object) else {
            continue;
        };
        let mut receivers = vec![read.map, object];
        receivers.extend(names_in(predicate));
        if is_repeating_key(scopes, &read, repeat.node)
            && !runs_once_per_key(text, repeat, read.map)
            && !changed_inside(text, repeat.node, &receivers)
            && !reads_loop_state(scopes, predicate, repeat.node)
        {
            let scan = call.node("callee").map_or("", |callee| text_of(text, callee));
            let message = format!(
                "`{scan}` scans the collection of `{}` with a test that reads nothing of the current element, so every \
                 element with \
                 the same key repeats the same scan. Work the answer out once per key (before the loop, or kept in a \
                 `Map` by key) and read it here.",
                text_of(text, read.key)
            );
            found.push((call, message));
        }
    }
    for (node, message) in found {
        context.report_range(RULE, node.start(), Some(node.end()), message);
    }
}
