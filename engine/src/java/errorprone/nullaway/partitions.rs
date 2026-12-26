//! The map `Collectors.partitioningBy` builds holds both `true` and `false`, and cannot be changed.
use super::super::Context;
use super::super::parts::only_argument;
use crate::engine::source::{children, parent, walk};
use crate::java::helpers::declarators;
use crate::java::types::expr::{Binding, unwrap};
use tree_sitter::Node;

/// `partitioningBy` with the predicate alone: a downstream collector may leave `null` behind.
fn partitioned(context: &Context, value: Node) -> bool {
    let value = unwrap(value);
    let collected = value.kind() == "method_invocation"
        && value
            .child_by_field_name("name")
            .is_some_and(|name| context.text(name) == "collect");
    let Some(collector) = only_argument(value)
        .filter(|_| collected)
        .map(unwrap)
        .filter(|collector| collector.kind() == "method_invocation")
    else {
        return false;
    };
    only_argument(collector).is_some()
        && context.resolver.resolve_call(collector).is_some_and(|found| {
            found.declaring == "java.util.stream.Collectors" && found.method.name == "partitioningBy"
        })
}

fn assigns(context: &Context, scope: Node, name: &str) -> bool {
    let mut assigned = false;
    walk(scope, |node| {
        assigned |= node.kind() == "assignment_expression"
            && node
                .child_by_field_name("left")
                .is_some_and(|left| context.text(left) == name);
    });
    assigned
}

/// Whether a name stands for a local that starts as a partition and that nothing in its scope assigns again.
fn local_partition(context: &Context, usage: Node) -> bool {
    let name = context.text(usage);
    if !matches!(context.resolver.binding(usage, name), Some(Binding::Local(_))) {
        return false;
    }
    let is_named = |declarator: &Node| {
        let written = declarator.child_by_field_name("name");
        written.is_some_and(|written| context.text(written) == name)
    };
    let mut inner = usage;
    while let Some(scope) = parent(inner) {
        let before = children(scope)
            .into_iter()
            .filter(|part| part.kind() == "local_variable_declaration" && part.end_byte() <= usage.start_byte());
        let mut before = before.flat_map(declarators);
        if let Some(declarator) = before.find(is_named) {
            let group = parent(scope).filter(|_| scope.kind() == "switch_block_statement_group");
            let value = declarator.child_by_field_name("value");
            return value.is_some_and(|value| partitioned(context, value))
                && !assigns(context, group.unwrap_or(scope), name);
        }
        if matches!(scope.kind(), "method_declaration" | "constructor_declaration") {
            return false;
        }
        inner = scope;
    }
    false
}

/// `map.get(true)` on a map from `partitioningBy`, written in place or kept in a local.
pub(super) fn holds_both_keys(context: &Context, call: Node) -> bool {
    let Some(key) = only_argument(call) else { return false };
    if !matches!(unwrap(key).kind(), "true" | "false") {
        return false;
    }
    let Some(object) = call.child_by_field_name("object").map(unwrap) else {
        return false;
    };
    if object.kind() == "identifier" {
        local_partition(context, object)
    } else {
        partitioned(context, object)
    }
}
