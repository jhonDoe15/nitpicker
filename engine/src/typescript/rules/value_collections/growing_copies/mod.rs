//! `growing-copies/regions.mts`: whether an assignment that copies its own target runs on every pass of a repeat.
pub mod copies;
pub mod spreads;

use super::costly_forms::scans::fixed::{only_fixed_repeats, LOOPS};
use crate::typescript::rules::repeated_runs::{callback_role, is_function, member_chain, member_name, outer_of, some_node, Role};
use crate::typescript::rules::repeated_work::{first_def, text_of};
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;

const LISTENING: &[&str] = &["addEventListener", "addListener", "on", "prependListener"];
const LEAVING: &[&str] = &["BreakStatement", "ReturnStatement", "ThrowStatement"];

fn is_data_listener(function: Node) -> bool {
    let Some(call) = function.parent().filter(|call| call.is("CallExpression")) else { return false };
    let arguments = call.nodes("arguments");
    let (Some(event), Some(listener)) = (arguments.first(), arguments.get(1)) else { return false };
    let listens = call.node("callee").and_then(member_name).is_some_and(|name| LISTENING.contains(&name.as_str()));
    let streamed = event.is("Literal") && event.text("value").is_some_and(|value| value == "data" || value == "message");
    listens && streamed && *listener == function
}

fn is_repeated_part(parent: Node, child: Node) -> bool {
    LOOPS.contains(&parent.kind()) && ["body", "test", "update"].iter().any(|key| parent.node(key) == Some(child))
}

fn repeated_region(node: Node, listeners: bool) -> Option<Node> {
    let mut child = node;
    for parent in node.ancestors() {
        if is_function(parent) {
            let repeats = callback_role(parent) == Some(Role::Callback) || (listeners && is_data_listener(parent));
            return repeats.then_some(parent);
        }
        if is_repeated_part(parent, child) {
            return Some(parent);
        }
        child = parent;
    }
    None
}

fn target_root(node: Node) -> Option<Node> {
    let chain = member_chain(node);
    let fixed_keys = chain.iter().all(|link| {
        !link.is("MemberExpression") || !link.flag("computed") || link.node("property").is_some_and(|property| property.is("Literal"))
    });
    chain.last().copied().filter(|root| fixed_keys && (root.is("Identifier") || root.is("ThisExpression")))
}

fn boundary_of<'v>(scopes: &Scopes<'_, 'v>, root: Node<'v>) -> Node<'v> {
    let declared = if root.is("Identifier") {
        first_def(scopes, root).map(|definition| definition.name)
    } else {
        root.ancestors().find(|node| node.is("ClassBody"))
    };
    declared.unwrap_or_else(|| root.ancestors().last().unwrap_or(root))
}

fn starts_again(text: &str, region: Node, site: Node) -> bool {
    let Some(written) = site.node("left").map(|left| text_of(text, left)) else { return false };
    some_node(region, &mut |node| {
        if !node.is("AssignmentExpression") || node == site {
            return false;
        }
        let other = node.node("left").map(|left| text_of(text, left));
        other.is_some_and(|other| other == written || written.strip_prefix(other).is_some_and(|rest| rest.starts_with('.')))
    })
}

fn leaves_after(site: Node) -> bool {
    let block = outer_of(site).parent().and_then(|statement| statement.parent()).filter(|block| block.is("BlockStatement"));
    block.and_then(|block| block.nodes("body").last().copied()).is_some_and(|last| LEAVING.contains(&last.kind()))
}

/// `growsEveryPass`: the target lives outside the repeat and nothing starts it again.
pub fn grows_every_pass<'v>(scopes: &Scopes<'_, 'v>, text: &str, site: Node<'v>, listeners: bool) -> bool {
    let Some(region) = repeated_region(site, listeners) else { return false };
    let Some(root) = site.node("left").and_then(target_root) else { return false };
    let boundary = boundary_of(scopes, root);
    !region.contains(boundary)
        && !starts_again(text, region, site)
        && !leaves_after(site)
        && !only_fixed_repeats(scopes, site, boundary)
}

/// `assignedFrom`: the plain assignment whose value this is.
pub fn assigned_from(value: Node) -> Option<Node> {
    let outer = outer_of(value);
    outer.parent().filter(|parent| {
        parent.is("AssignmentExpression") && parent.text("operator").as_deref() == Some("=") && parent.node("right") == Some(outer)
    })
}
