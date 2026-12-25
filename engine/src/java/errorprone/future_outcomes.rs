//! The dropped futures FutureReturnValueIgnored leaves alone, departing from Error Prone (#4063): the call submits to an
//! executor a task that catches every failure itself and only logs it or hands it to another future, or it is handed a
//! callback that is handed the failure and reads it. A stage (`thenAccept`, `thenApply`, ...) is not a submission: its
//! future also carries the failure of the stage before, which its lambda never sees. `now()` and `in(..)` of a Play
//! `Job` are left alone too: its `call()` hands every failure to `onException`, which logs it. Anything else stays
//! reported.
use super::Context;
use crate::engine::nodes::sitter::code_children;
use crate::engine::source::{children, named_children, parent, walk};
use crate::java::types::model::Type;
use crate::java::types::scope::enclosing_types;
use tree_sitter::Node;

const THROWABLE: &str = "java.lang.Throwable";
/// Receivers whose calls in a catch only record the failure: loggers, the standard streams, a future to complete.
const RECORDERS: [&str; 8] = [
    "org.slf4j.Logger",
    "org.apache.logging.log4j.Logger",
    "java.util.logging.Logger",
    "java.lang.System.Logger",
    "org.jboss.logging.BasicLogger",
    "java.io.PrintStream",
    "java.util.concurrent.CompletableFuture",
    THROWABLE,
];

/// A class name inside a type argument, through a `? super` or `? extends` bound.
fn bound_name(kind: &Type) -> Option<String> {
    match kind {
        Type::Class(name, _) => Some(name.clone()),
        Type::Bounded(_, inner) => bound_name(inner),
        _ => None,
    }
}

fn reads(context: &Context, body: Node, name: &str) -> bool {
    let mut found = false;
    walk(body, |part| {
        found |= part.kind() == "identifier" && context.text(part) == name
    });
    found
}

/// The names of a lambda's parameters, in order.
fn lambda_names<'c>(context: &'c Context, lambda: Node) -> Vec<&'c str> {
    let Some(list) = lambda.child_by_field_name("parameters") else {
        return Vec::new();
    };
    if list.kind() == "identifier" {
        return vec![context.text(list)];
    }
    code_children(list)
        .into_iter()
        .filter_map(|part| match part.kind() {
            "identifier" => Some(context.text(part)),
            _ => part.child_by_field_name("name").map(|name| context.text(name)),
        })
        .collect()
}

fn anonymous_methods(creation: Node) -> Vec<Node> {
    let body = children(creation).into_iter().find(|part| part.kind() == "class_body");
    body.map(named_children)
        .unwrap_or_default()
        .into_iter()
        .filter(|member| member.kind() == "method_declaration")
        .collect()
}

/// A lambda or anonymous class handed the failure as a `Throwable` parameter, which its body reads.
fn takes_failure(context: &Context, argument: Node) -> bool {
    let index = context.resolver.index;
    let failure = |kind: &Type| bound_name(kind).is_some_and(|name| index.is_subtype(&name, THROWABLE));
    match argument.kind() {
        "lambda_expression" => {
            let Some(target) = context.resolver.type_of(argument) else {
                return false;
            };
            let Some((class, method)) = index.functional_method(&target.name()) else {
                return false;
            };
            let map = index.member_map(&target, &class.name);
            let names = lambda_names(context, argument);
            let Some(body) = argument.child_by_field_name("body") else {
                return false;
            };
            method
                .generic_parameters
                .iter()
                .zip(names)
                .any(|(parameter, name)| failure(&parameter.substitute(&map)) && reads(context, body, name))
        }
        "object_creation_expression" => anonymous_methods(argument).into_iter().any(|declared| {
            let Some(body) = declared.child_by_field_name("body") else {
                return false;
            };
            let list = declared.child_by_field_name("parameters");
            list.map(named_children)
                .unwrap_or_default()
                .into_iter()
                .filter(|part| part.kind() == "formal_parameter")
                .any(|parameter| {
                    let named = parameter
                        .child_by_field_name("name")
                        .is_some_and(|name| reads(context, body, context.text(name)));
                    named
                        && context
                            .resolver
                            .declared_type(parameter, None)
                            .is_some_and(|kind| failure(&kind))
                })
        }),
        _ => false,
    }
}

/// Every call in the block only records the failure: on a logger, a standard stream, a future or the exception.
fn only_records(context: &Context, block: Node) -> bool {
    let index = context.resolver.index;
    let mut fine = true;
    walk(block, |part| match part.kind() {
        "method_invocation" => {
            let owner = part
                .child_by_field_name("object")
                .and_then(|object| context.resolver.type_of(object));
            let name = owner.map(|owner| owner.erased().name());
            fine &= name.is_some_and(|name| RECORDERS.iter().any(|recorder| index.is_subtype(&name, recorder)));
        }
        "object_creation_expression" | "throw_statement" | "lambda_expression" | "method_reference" => fine = false,
        _ => {}
    });
    fine
}

/// A body whose one statement is a `try` without `finally`, with a catch of `Exception` or `Throwable`, whose catches
/// only record the failure: no failure of the task reaches the future.
fn guarded(context: &Context, body: Node) -> bool {
    let index = context.resolver.index;
    let parts = code_children(body);
    let [attempt] = parts.as_slice() else { return false };
    if attempt.kind() != "try_statement" {
        return false;
    }
    let clauses: Vec<Node> = children(*attempt)
        .into_iter()
        .filter(|part| matches!(part.kind(), "catch_clause" | "finally_clause"))
        .collect();
    if clauses.is_empty() || clauses.iter().any(|clause| clause.kind() == "finally_clause") {
        return false;
    }
    let broad = clauses.iter().any(|clause| {
        let parameter = children(*clause)
            .into_iter()
            .find(|inner| inner.kind() == "catch_formal_parameter");
        let written = parameter
            .into_iter()
            .flat_map(children)
            .filter(|inner| inner.kind() == "catch_type")
            .flat_map(named_children);
        written
            .filter_map(|kind| context.resolver.type_node(kind))
            .any(|kind| index.is_subtype("java.lang.Exception", &kind.erased().name()))
    });
    broad
        && clauses.iter().all(|clause| {
            clause
                .child_by_field_name("body")
                .is_some_and(|block| only_records(context, block))
        })
}

/// The task handed to the call catches every failure itself.
fn guarded_task(context: &Context, argument: Node) -> bool {
    match argument.kind() {
        "lambda_expression" => argument
            .child_by_field_name("body")
            .is_some_and(|body| body.kind() == "block" && guarded(context, body)),
        "object_creation_expression" => {
            let methods = anonymous_methods(argument);
            !methods.is_empty()
                && methods.iter().all(|method| {
                    method
                        .child_by_field_name("body")
                        .is_some_and(|body| guarded(context, body))
                })
        }
        _ => false,
    }
}

/// The call hands a task to an executor (by the receiver's type), so the task body is the whole computation.
fn submits(context: &Context, call: Node) -> bool {
    let Some(owner) = call
        .child_by_field_name("object")
        .and_then(|object| context.resolver.type_of(object))
    else {
        return false;
    };
    let (owner, index) = (owner.erased().name(), context.resolver.index);
    match call.child_by_field_name("name").map(|name| context.text(name)) {
        Some("submit") => index.is_subtype(&owner, "java.util.concurrent.ExecutorService"),
        Some("schedule" | "scheduleAtFixedRate" | "scheduleWithFixedDelay") => {
            index.is_subtype(&owner, "java.util.concurrent.ScheduledExecutorService")
        }
        _ => false,
    }
}

/// `now()` or `in(..)` as Play's `Job` declares it, on a job that keeps Play's `call` and `onException`.
fn launches_play_job(context: &Context, call: Node) -> bool {
    let launcher = call
        .child_by_field_name("name")
        .is_some_and(|name| matches!(context.text(name), "now" | "in"));
    if !launcher
        || context
            .resolver
            .resolve_call(call)
            .is_none_or(|called| called.declaring != "play.jobs.Job")
    {
        return false;
    }
    let job = match call.child_by_field_name("object") {
        Some(object) if object.kind() == "object_creation_expression" && !anonymous_methods(object).is_empty() => {
            return false;
        }
        Some(object) => context.resolver.type_of(object).map(|kind| kind.erased().name()),
        None => enclosing_types(context.resolver.scope, call).into_iter().next(),
    };
    let kept = |job: &str, name: &str| {
        context
            .resolver
            .index
            .methods(job, name)
            .iter()
            .all(|(owner, _)| owner.name.starts_with("play."))
    };
    job.is_some_and(|job| kept(&job, "call") && kept(&job, "onException"))
}

/// The dropped future cannot carry a failure nobody sees: a task submitted to an executor catches its own failures, or
/// a callback argument is handed the failure and reads it, or the call launches a Play job.
pub fn handles_own_outcome(context: &Context, call: Node) -> bool {
    if launches_play_job(context, call) {
        return true;
    }
    let list = call
        .child_by_field_name("arguments")
        .filter(|list| parent(*list).is_some_and(|holder| holder.id() == call.id()));
    list.map(code_children)
        .unwrap_or_default()
        .into_iter()
        .any(|argument| (submits(context, call) && guarded_task(context, argument)) || takes_failure(context, argument))
}
