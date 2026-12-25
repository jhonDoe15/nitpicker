//! `no-release-outside-finally`: a pooled connection, query runner, session or lock released after code that can
//! throw or return early. Ported from `no-release-outside-finally.mts`.
use super::{acquired_name, can_fail_before, escapes, own_nodes, release_of, releases_in_recovery};
use crate::typescript::rules::Context;
use crate::typescript::rules::support::view::Node;

const RULE: &str = "no-release-outside-finally";

fn finding_at(body: &[Node], index: usize) -> Option<(u32, u32, String, String)> {
    let name = acquired_name(body[index])?;
    let later = &body[index + 1..];
    let position = later.iter().position(|item| {
        item.is("ExpressionStatement")
            && item
                .node("expression")
                .is_some_and(|expression| release_of(expression, &name).is_some())
    })?;
    if !can_fail_before(&later[..position], &name) {
        return None;
    }
    let nodes: Vec<Node> = later.iter().flat_map(|item| own_nodes(*item)).collect();
    let (call, method) = release_of(later[position].node("expression")?, &name)?;
    if releases_in_recovery(&nodes, &name) || escapes(&nodes, &name) {
        return None;
    }
    Some((call.start(), call.end(), name, method))
}

pub fn check(context: &mut Context) {
    let Some((view, _)) = context.estree else { return };
    let mut found = Vec::new();
    for block in view.nodes().filter(|node| node.is("BlockStatement")) {
        let body = block.nodes("body");
        found.extend((0..body.len()).filter_map(|index| finding_at(&body, index)));
    }
    for (start, end, resource, method) in found {
        let message = format!(
            "`{resource}.{method}()` runs after code that can throw or return early, so a failure skips it and the resource stays checked out until the pool runs dry or the process exits. Put the work in `try {{ ... }} finally {{ {resource}.{method}(); }}` or declare the resource with `await using`. An exception fits only when nothing between acquiring and releasing can fail or exit."
        );
        context.report_range(RULE, start, Some(end), message);
    }
}
