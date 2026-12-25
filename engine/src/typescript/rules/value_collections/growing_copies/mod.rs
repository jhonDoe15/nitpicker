//! `growing-copies/regions.mts`: whether an assignment that copies its own target runs on every pass of a repeat.
pub mod copies;
pub mod kept;
pub mod spreads;

use super::costly_forms::scans::fixed::{LOOPS, only_fixed_repeats};
use super::costly_forms::scans::repetition::runs_once;
use crate::typescript::rules::repeated_runs::{Role, callback_role, is_function, member_chain, member_name, outer_of};
use crate::typescript::rules::repeated_work::first_def;
use crate::typescript::rules::support::declared::Module;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use kept::{adds_nothing_new, rewrites, stays_short};

const LISTENING: &[&str] = &["addEventListener", "addListener", "on", "prependListener"];
const GLOBALS: &[&str] = &["document", "window"];

fn is_data_listener(function: Node) -> bool {
    let Some(call) = function.parent().filter(|call| call.is("CallExpression")) else {
        return false;
    };
    let arguments = call.nodes("arguments");
    let (Some(event), Some(listener)) = (arguments.first(), arguments.get(1)) else {
        return false;
    };
    let listens = call
        .node("callee")
        .and_then(member_name)
        .is_some_and(|name| LISTENING.contains(&name.as_str()));
    let streamed = event.is("Literal")
        && event
            .text("value")
            .is_some_and(|value| value == "data" || value == "message");
    listens && streamed && *listener == function
}

fn is_repeated_part(parent: Node, child: Node) -> bool {
    LOOPS.contains(&parent.kind())
        && ["body", "test", "update"]
            .iter()
            .any(|key| parent.node(key) == Some(child))
}

pub(super) fn is_called_at_once(function: Node) -> bool {
    let outer = outer_of(function);
    outer
        .parent()
        .is_some_and(|parent| parent.is("CallExpression") && parent.node("callee") == Some(outer))
}

pub(super) fn repeated_region(node: Node, listeners: bool) -> Option<Node> {
    let mut child = node;
    for parent in node.ancestors() {
        if is_function(parent) && !is_called_at_once(parent) {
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
        !link.is("MemberExpression")
            || !link.flag("computed")
            || link.node("property").is_some_and(|property| property.is("Literal"))
    });
    chain
        .last()
        .copied()
        .filter(|root| fixed_keys && (root.is("Identifier") || root.is("ThisExpression")))
}

fn sets_up(write: Node, listener: Node) -> bool {
    let added = listener.parent().unwrap_or(listener);
    let within = |node: Node| {
        node.ancestors()
            .find(|ancestor| is_function(*ancestor))
            .map(|function| function.start())
    };
    write.end() <= added.start() && within(write) == within(added)
}

fn boundary_of<'v>(scopes: &Scopes<'_, 'v>, root: Node<'v>) -> Node<'v> {
    let declared = if root.is("Identifier") {
        first_def(scopes, root).map(|definition| definition.name)
    } else {
        root.ancestors().find(|node| node.is("ClassBody"))
    };
    declared.unwrap_or_else(|| root.ancestors().last().unwrap_or(root))
}

/// `growsEveryPass`: the target lives outside the repeat and nothing starts it again.
pub fn grows_every_pass<'v>(module: &Module<'_, '_, 'v>, text: &str, site: Node<'v>, listeners: bool) -> bool {
    let Some(region) = repeated_region(site, listeners) else {
        return false;
    };
    let Some(root) = site.node("left").and_then(target_root) else {
        return false;
    };
    let live = root.is("Identifier")
        && root.name().is_some_and(|name| GLOBALS.contains(&name.as_ref()))
        && first_def(module, root).is_none();
    let boundary = boundary_of(module, root);
    let listening = listeners && is_function(region) && is_data_listener(region);
    let file = site.ancestors().last().unwrap_or(region);
    let same_holder = |node: Node<'v>| {
        target_root(node).is_some_and(|other| boundary_of(module, other) == boundary) && !sets_up(node, region)
    };
    !live
        && !region.contains(boundary)
        && !rewrites(text, region, site, &|_| true)
        && !(listening && rewrites(text, file, site, &same_holder))
        && !stays_short(text, region, site)
        && !adds_nothing_new(module, region, site)
        && !runs_once(site, boundary)
        && !only_fixed_repeats(module, site, boundary)
}

/// `assignedFrom`: the plain assignment whose value this is.
pub fn assigned_from(value: Node) -> Option<Node> {
    let outer = outer_of(value);
    outer.parent().filter(|parent| {
        parent.is("AssignmentExpression")
            && parent.text("operator").as_deref() == Some("=")
            && parent.node("right") == Some(outer)
    })
}
