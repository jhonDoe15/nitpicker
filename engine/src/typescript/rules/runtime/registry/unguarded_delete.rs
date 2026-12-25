//! `no-unguarded-registry-delete`: a teardown that deletes a registry entry by key without checking that the entry
//! is still its own registration. Ported from `no-unguarded-registry-delete.mts`.
use super::entries::{compares_entry, later_registration};
use crate::typescript::rules::Context;
use crate::typescript::rules::runtime::lifecycles::scopes::{callee_property, nearest_function};

const RULE: &str = "no-unguarded-registry-delete";

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let source = context.file.text;
    let mut found = Vec::new();
    for call in view.nodes().filter(|node| node.is("CallExpression")) {
        let is_member = call.node("callee").is_some_and(|callee| callee.is("MemberExpression"));
        if !is_member || callee_property(call).as_deref() != Some("delete") || call.nodes("arguments").len() != 1 {
            continue;
        }
        let Some(teardown) = nearest_function(call) else {
            continue;
        };
        let Some(registration) = later_registration(scopes, source, call, teardown) else {
            continue;
        };
        if compares_entry(source, teardown, &registration) {
            continue;
        }
        let (map, key, value) = (&registration.map, &registration.key, &registration.value);
        let message = format!(
            "{map}.delete({key}) runs later, in a teardown of the call that did {map}.set({key}, {value}), without checking that the entry is still {value}. If a newer registration took the same key in between, this teardown removes it. Check first: `if ({map}.get({key}) === {value}) {{ {map}.delete({key}); }}`. An exception fits only when the key can never be registered twice."
        );
        found.push((call.start(), call.end(), message));
    }
    for (start, end, message) in found {
        context.report_range(RULE, start, Some(end), message);
    }
}
