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
    let units = units(context, (&own, class), &members);
    let armed = two
        && units
            .iter()
            .any(|unit| two_locks::armed(context, &own, unit.method, &unit.nodes));
    for Unit { method, nodes, label } in &units {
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

/// A method javac makes of the code of a class.
struct Unit<'a> {
    method: Node<'a>,
    nodes: Vec<Node<'a>>,
    label: String,
}

/// The methods javac makes of these members: one of each member, and one of each lambda in it.
fn units<'a>(context: &Context<'a>, (own, class): (&str, Node<'a>), members: &[Node<'a>]) -> Vec<Unit<'a>> {
    let mut units = Vec::new();
    let mut add = |method: Node<'a>, label: Option<String>, nodes| {
        units.extend(label.map(|label| Unit { method, nodes, label }));
    };
    for member in members
        .iter()
        .filter(|member| !TYPE_DECLARATIONS.contains(&member.kind()))
    {
        let mut nodes = Vec::new();
        let mut lambdas = Vec::new();
        own_nodes(*member, &mut nodes, &mut lambdas);
        add(*member, member_label(context, own, class, *member), nodes);
        while let Some(lambda) = lambdas.pop() {
            let mut nodes = Vec::new();
            own_nodes(lambda, &mut nodes, &mut lambdas);
            add(lambda, super::names::lambda(context, lambda), nodes);
        }
    }
    units
}
