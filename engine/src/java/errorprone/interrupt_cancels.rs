//! When an InterruptedExceptionSwallowed catch cancels the work itself, so losing the interrupt costs nothing: it
//! cancels the very future or executor the `try` waits on, before anything but logging, and no loop runs on after it.
//! The `pmd/SwallowedInterrupt` rule reads the same shape.
use super::Context;
use crate::engine::nodes::sitter::code_children;
use crate::engine::source::{named_children, parent, walk};
use tree_sitter::Node;

pub(super) const LOOPS: [&str; 4] = [
    "while_statement",
    "do_statement",
    "for_statement",
    "enhanced_for_statement",
];
const SCOPES: [&str; 5] = [
    "method_declaration",
    "constructor_declaration",
    "compact_constructor_declaration",
    "lambda_expression",
    "class_body",
];
const WAITS: [&str; 5] = ["get", "await", "awaitTermination", "invokeAll", "invokeAny"];
const LOGGERS: [&str; 5] = [
    "org.slf4j.Logger",
    "org.apache.logging.log4j.Logger",
    "java.util.logging.Logger",
    "java.lang.System.Logger",
    "java.io.PrintStream",
];

pub(super) fn called<'t>(call: Node<'t>, context: &Context, name: &str, arguments: usize) -> bool {
    call.kind() == "method_invocation"
        && call
            .child_by_field_name("name")
            .is_some_and(|written| context.text(written) == name)
        && call.child_by_field_name("arguments").is_some_and(|list| {
            named_children(list)
                .iter()
                .filter(|part| !part.kind().ends_with("comment"))
                .count()
                == arguments
        })
}

fn owner_is(context: &Context, call: Node, above: &str) -> bool {
    let owner = call
        .child_by_field_name("object")
        .and_then(|object| context.resolver.type_of(object));
    owner.is_some_and(|owner| context.resolver.index.is_subtype(&owner.erased().name(), above))
}

fn call_of(statement: Node) -> Option<Node> {
    (statement.kind() == "expression_statement")
        .then(|| named_children(statement).into_iter().next())
        .flatten()
}

/// A statement that only logs: a call on a logger or a standard stream.
fn logs(context: &Context, statement: Node) -> bool {
    call_of(statement).is_some_and(|call| LOGGERS.iter().any(|logger| owner_is(context, call, logger)))
}

/// The names of the futures and executors the `try` waits on: receivers of `get()`, `awaitTermination()` and the like.
fn waited<'c>(context: &'c Context, attempt: Node) -> Vec<&'c str> {
    let mut names = Vec::new();
    if let Some(body) = attempt.child_by_field_name("body") {
        walk(body, |part| {
            let waits = part.kind() == "method_invocation"
                && part
                    .child_by_field_name("name")
                    .is_some_and(|name| WAITS.contains(&context.text(name)));
            if let Some(object) = part
                .child_by_field_name("object")
                .filter(|object| waits && object.kind() == "identifier")
            {
                names.push(context.text(object));
            }
        });
    }
    names
}

/// No loop runs on after the catch: there is none around it, the catch returns or throws, or it breaks out of the one
/// loop it sits directly in.
fn leaves_loops(attempt: Node, block: Node) -> bool {
    let around = std::iter::successors(parent(attempt), |at| parent(*at)).take_while(|at| !SCOPES.contains(&at.kind()));
    let loops = around.filter(|at| LOOPS.contains(&at.kind())).count();
    let last = code_children(block).last().copied();
    let exits = last.is_some_and(|last| matches!(last.kind(), "return_statement" | "throw_statement"));
    let breaks = last.is_some_and(|last| last.kind() == "break_statement" && named_children(last).is_empty());
    let holder = parent(attempt)
        .map(|holder| {
            if holder.kind() == "block" {
                parent(holder)
            } else {
                Some(holder)
            }
        })
        .flatten();
    loops == 0 || exits || (loops == 1 && breaks && holder.is_some_and(|holder| LOOPS.contains(&holder.kind())))
}

/// The catch cancels the work the `try` waits on (`shutdownNow()` on that executor, `cancel(true)` on that future) as
/// its first statement after logging, and no loop runs on after it.
pub(super) fn cancels(context: &Context, attempt: Node, block: Node) -> bool {
    if !leaves_loops(attempt, block) {
        return false;
    }
    let names = waited(context, attempt);
    let first = code_children(block)
        .into_iter()
        .find(|statement| !logs(context, *statement));
    first.and_then(call_of).is_some_and(|part| {
        let given = part.child_by_field_name("arguments").and_then(|list| {
            named_children(list)
                .into_iter()
                .find(|inner| !inner.kind().ends_with("comment"))
        });
        let stops =
            called(part, context, "shutdownNow", 0) && owner_is(context, part, "java.util.concurrent.ExecutorService");
        let cancelled = called(part, context, "cancel", 1)
            && given.is_some_and(|given| given.kind() == "true")
            && owner_is(context, part, "java.util.concurrent.Future");
        let same = part
            .child_by_field_name("object")
            .is_some_and(|object| object.kind() == "identifier" && names.contains(&context.text(object)));
        (stops || cancelled) && same
    })
}
