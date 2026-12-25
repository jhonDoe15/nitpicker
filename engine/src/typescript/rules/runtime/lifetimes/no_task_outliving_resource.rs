//! `no-task-outliving-resource`: a task that uses a resource and is not awaited before the block that disposes the
//! resource ends. Ported from `no-task-outliving-resource.mts`.
use super::forms::{Message, detached_form};
use super::regions::{ResourceRegion, finally_regions, references_in, using_regions};
use crate::typescript::rules::Context;
use crate::typescript::rules::support::scope::Scopes;
use std::collections::HashSet;

const RULE: &str = "no-task-outliving-resource";
const EXCEPTION_ROUTE: &str =
    " An exception fits only when the task owns the resource or the resource lives as long as the process.";
const AWAIT_ADVICE: &str = "await the task before the block ends (await Promise.all([...]) for several), or open and close the resource inside the task";

fn message_of(message: Message, owner: &str, name: &str) -> String {
    match message {
        Message::Detached => format!(
            "This task is detached with void, but the {owner} disposes {name} when the block ends, so the task can run on a closed resource. {AWAIT_ADVICE}.{EXCEPTION_ROUTE}"
        ),
        Message::Deferred => format!(
            "This timer or microtask runs after the block ends, but the {owner} has disposed {name} by then. Resolve a promise from the callback and await it inside the block, or open and close the resource inside the callback.{EXCEPTION_ROUTE}"
        ),
        Message::Unawaited => format!(
            "This promise is never awaited, but the {owner} disposes {name} when the block ends, so the task can run on a closed resource. {AWAIT_ADVICE}.{EXCEPTION_ROUTE}"
        ),
        Message::Returned => format!(
            "This returns the promise without awaiting it, so the {owner} disposes {name} before the task finishes. Write return await ..., or {AWAIT_ADVICE}.{EXCEPTION_ROUTE}"
        ),
    }
}

fn check_region(
    scopes: &Scopes,
    entry: &ResourceRegion,
    reported: &mut HashSet<u32>,
    found: &mut Vec<(u32, u32, String)>,
) {
    for identifier in references_in(scopes, entry) {
        let Some((message, node)) = detached_form(scopes, identifier, entry.region) else {
            continue;
        };
        if reported.insert(node.index) {
            found.push((
                node.start(),
                node.end(),
                message_of(message, entry.owner, scopes.name(entry.variable)),
            ));
        }
    }
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let mut reported = HashSet::new();
    let mut found = Vec::new();
    for node in view.nodes() {
        let regions = match node.kind() {
            "VariableDeclaration" => using_regions(scopes, node),
            "TryStatement" => finally_regions(scopes, node),
            _ => continue,
        };
        for entry in &regions {
            check_region(scopes, entry, &mut reported, &mut found);
        }
    }
    for (start, end, message) in found {
        context.report_range(RULE, start, Some(end), message);
    }
}
