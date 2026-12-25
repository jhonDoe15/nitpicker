//! Detectors about calls and methods that threads share: AtomicityProblem
//! (AT_OPERATION_SEQUENCE_ON_CONCURRENT_ABSTRACTION), FindUnsyncGet (UG_SYNC_SET_UNSYNC_GET) and the three that
//! look at held monitors: FindSleepWithLockHeld (SWL_SLEEP_WITH_LOCK_HELD), FindTwoLockWait (TLW_TWO_LOCK_WAIT),
//! FindMismatchedWaitOrNotify (MWN_MISMATCHED_WAIT, MWN_MISMATCHED_NOTIFY) and, on `synchronized` blocks,
//! SynchronizeAndNullCheckField (NP_SYNC_AND_NULL_CHECK_FIELD).
mod getters;
mod mismatched;
mod monitors;
mod sequences;
mod sleep;
mod sync_null;
mod two_locks;

use super::Context;
use super::statements::{member_label, own_nodes};
use crate::engine::source::children;
use crate::java::types::scope::TYPE_DECLARATIONS;
use tree_sitter::Node;

pub fn concurrent<'a>(context: &Context<'a>, class: Node<'a>) {
    let Some(own) = context.resolver.scope.names.get(&class.id()).cloned() else {
        return;
    };
    let Some(body) = class
        .child_by_field_name("body")
        .or_else(|| children(class).into_iter().find(|part| part.kind() == "class_body"))
    else {
        return;
    };
    let members = super::place::members(body);
    if context.wants(&[getters::PATTERN]) {
        getters::check(context, &own, class, &members);
    }
    let text = context.text(body);
    let sequence = context.wants(&[sequences::PATTERN]) && text.contains("put");
    let sleep = context.wants(&[sleep::PATTERN]) && text.contains("sleep");
    let two = context.wants(&[two_locks::PATTERN]) && text.contains("wait") && text.contains("notify");
    let mismatched = context.wants(mismatched::PATTERNS) && (text.contains("wait") || text.contains("notify"));
    let sync_null = context.wants(&[sync_null::PATTERN]) && text.contains("synchronized") && text.contains("null");
    if !(sequence || sleep || two || mismatched || sync_null) {
        return;
    }
    // The methods javac makes of the class's code: each member, and each lambda in one.
    let mut units: Vec<(Node<'a>, Vec<Node<'a>>, String)> = Vec::new();
    for member in members
        .iter()
        .filter(|member| !TYPE_DECLARATIONS.contains(&member.kind()))
    {
        let mut nodes = Vec::new();
        let mut lambdas = Vec::new();
        own_nodes(*member, &mut nodes, &mut lambdas);
        if let Some(label) = member_label(context, &own, class, *member) {
            units.push((*member, nodes, label));
        }
        while let Some(lambda) = lambdas.pop() {
            let mut nodes = Vec::new();
            own_nodes(lambda, &mut nodes, &mut lambdas);
            if let Some(label) = super::names::lambda(context, lambda) {
                units.push((lambda, nodes, label));
            }
        }
    }
    let armed = two
        && units
            .iter()
            .any(|(method, nodes, _)| two_locks::armed(context, &own, *method, nodes));
    for (method, nodes, label) in &units {
        if sequence {
            sequences::check(context, &own, nodes, label);
        }
        if sleep {
            sleep::check(context, &own, *method, nodes, label);
        }
        if armed {
            two_locks::check(context, &own, *method, nodes, label);
        }
        if mismatched {
            mismatched::check(context, &own, *method, nodes, label);
        }
        if sync_null {
            sync_null::check(context, nodes, label);
        }
    }
}
