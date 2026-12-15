//! InterruptedExceptionSwallowed: an interruption is caught as a plain `Exception` or `Throwable`.
//!
//! Departs from Error Prone (#4050): a `throws Exception` declaration is not reported, as nothing is caught there, and
//! neither is a catch where losing the interrupt costs nothing: it cancels the work itself, `get()` runs on the very
//! future a completion callback was handed, or the interrupt ends the loop of a `Thread`'s `run()`. A catch that stays
//! in a loop says what losing the interrupt costs there, a loop on a stop flag of its own included.
use super::Context;
use super::fixes::Fix;
use super::unused::statements;
use super::throws::thrown_in_try;
use crate::engine::source::{children, named_children, parent, walk};
use crate::java::helpers::has_modifier;
use crate::java::types::scope::enclosing_type;
use tree_sitter::Node;

const NAME: &str = "InterruptedExceptionSwallowed";
const INTERRUPTED: &str = "java.lang.InterruptedException";
const FUTURE: &str = "java.util.concurrent.Future";
const CAUGHT: &str = "This catch block appears to be catching an explicitly declared InterruptedException as an Exception/Throwable and not handling the interruption separately.";
const STOPS_ON_FLAG: &str = "It sits in a loop that stops on the interrupt flag, and this catch clears that flag, so the thread keeps running after it was asked to stop.";
const OWN_FLAG: &str = "It sits in a loop that stops only on a flag of its own, so the thread keeps running after it was asked to stop, until someone sets that flag.";
const ENDLESS: &str = "It sits in a loop with no other way to stop, so the thread keeps running after it was asked to stop.";
const ITEMS: &str = "It sits in a loop over items, so a cancelled task still works through the rest of them.";
const LOOPS: [&str; 4] = ["while_statement", "do_statement", "for_statement", "enhanced_for_statement"];
const BOUNDARIES: [&str; 6] =
    ["method_declaration", "constructor_declaration", "compact_constructor_declaration", "lambda_expression", "class_body", "static_initializer"];

fn listed(context: &Context, method: Node) -> Vec<Option<String>> {
    let clause = children(method).into_iter().find(|part| part.kind() == "throws");
    clause.map(named_children).unwrap_or_default().into_iter().map(|kind| context.resolver.type_node(kind).map(|kind| kind.erased().name())).collect()
}

/// Lets the catch clause restore the interrupt when it caught one.
fn restoring(clause: Node, name: &str) -> Fix {
    let text = format!("if ({name} instanceof InterruptedException) {{\nThread.currentThread().interrupt();\n}}\n");
    let Some(block) = clause.child_by_field_name("body") else { return Fix::new() };
    match statements(block).first() {
        Some(first) => Fix::new().insert(first.start_byte(), text),
        None => Fix::replace(block.start_byte(), block.end_byte(), format!("{{{text}}}")),
    }
}

fn checks_interruption(context: &Context, block: Node) -> bool {
    let mut found = false;
    walk(block, |part| {
        if part.kind() != "instanceof_expression" {
            return;
        }
        let written = part.child_by_field_name("right").or_else(|| {
            let pattern = part.child_by_field_name("pattern").filter(|pattern| pattern.kind() == "type_pattern")?;
            named_children(pattern).into_iter().find(|inner| inner.kind() != "modifiers")
        });
        let kind = written.and_then(|written| context.resolver.type_node(written));
        found |= kind.is_some_and(|kind| context.resolver.index.is_subtype(&kind.erased().name(), INTERRUPTED));
    });
    found
}

fn rethrown(context: &Context, clause: Node, name: &str) -> bool {
    let mut found = false;
    walk(clause, |part| {
        if part.kind() == "throw_statement" {
            let thrown = named_children(part).into_iter().find(|inner| !inner.kind().ends_with("comment"));
            found |= thrown.is_some_and(|thrown| thrown.kind() == "identifier" && context.text(thrown) == name && holds(context, clause, thrown));
        }
    });
    found
}

/// The name still stands for the variable of the catch clause where it is used.
fn holds(context: &Context, clause: Node, usage: Node) -> bool {
    match super::vars::named(context, usage) {
        Some(super::vars::Named::Other(found)) => parent(found).is_some_and(|holder| holder.id() == clause.id()) && found.kind() == "catch_formal_parameter",
        _ => false,
    }
}

fn declares_interruption(context: &Context, clause: Node) -> bool {
    let around = std::iter::successors(parent(clause), |at| parent(*at))
        .find(|at| matches!(at.kind(), "method_declaration" | "constructor_declaration" | "compact_constructor_declaration"));
    around.is_some_and(|around| listed(context, around).iter().any(|kind| kind.as_deref() == Some(INTERRUPTED)))
}

fn called<'t>(call: Node<'t>, context: &Context, name: &str, arguments: usize) -> bool {
    call.kind() == "method_invocation"
        && call.child_by_field_name("name").is_some_and(|written| context.text(written) == name)
        && call.child_by_field_name("arguments").is_some_and(|list| named_children(list).iter().filter(|part| !part.kind().ends_with("comment")).count() == arguments)
}

fn owner_is(context: &Context, call: Node, above: &str) -> bool {
    let owner = call.child_by_field_name("object").and_then(|object| context.resolver.type_of(object));
    owner.is_some_and(|owner| context.resolver.index.is_subtype(&owner.erased().name(), above))
}

/// The catch cancels the work itself as one of its own statements: `shutdownNow()` on an executor service or
/// `cancel(true)` on a future. A call under a condition does not count, as the interrupt may take another path.
fn cancels(context: &Context, block: Node) -> bool {
    let expressions = statements(block).into_iter().filter(|statement| statement.kind() == "expression_statement");
    expressions.filter_map(|statement| named_children(statement).into_iter().next()).any(|part| {
        let given = part.child_by_field_name("arguments").and_then(|list| named_children(list).into_iter().find(|inner| !inner.kind().ends_with("comment")));
        let stops = called(part, context, "shutdownNow", 0) && owner_is(context, part, "java.util.concurrent.ExecutorService");
        let cancelled = called(part, context, "cancel", 1) && given.is_some_and(|given| given.kind() == "true") && owner_is(context, part, FUTURE);
        stops || cancelled
    })
}

/// `done.get()` where `done` is the parameter of a lambda handed to a method of a future: the callback runs once that
/// future completed, so `get()` does not wait.
fn done_get(context: &Context, call: Node) -> bool {
    if !called(call, context, "get", 0) {
        return false;
    }
    let Some(object) = call.child_by_field_name("object").filter(|object| object.kind() == "identifier") else { return false };
    let Some(super::vars::Named::Other(declared)) = super::vars::named(context, object) else { return false };
    let lambda = std::iter::successors(parent(declared), |at| parent(*at)).take(2).find(|at| at.kind() == "lambda_expression");
    let registered = lambda.and_then(parent).filter(|list| list.kind() == "argument_list").and_then(parent);
    let Some(owner) = registered.filter(|call| call.kind() == "method_invocation").and_then(|call| call.child_by_field_name("object")) else { return false };
    let index = context.resolver.index;
    let (Some(held), Some(owned)) = (context.resolver.type_of(object), context.resolver.type_of(owner)) else { return false };
    // The callback is handed the very future it was registered on: its parameter has the receiver's type, type
    // arguments included, so a future nested in the result (`CompletableFuture<Future<T>>`) does not count.
    index.is_subtype(&owned.erased().name(), FUTURE) && held == owned
}

/// Every call of the `try` that can throw the interruption is a `get()` on a completed future, and there is one.
fn waits_on_done_only(context: &Context, attempt: Node) -> bool {
    if attempt.child_by_field_name("body").is_none() {
        return false;
    }
    let (mut done, mut other) = (false, false);
    let parts = ["resources", "body"].into_iter().filter_map(|field| attempt.child_by_field_name(field));
    parts.for_each(|scope| walk(scope, |part| {
        if !matches!(part.kind(), "method_invocation" | "object_creation_expression") {
            return;
        }
        let throws = context.resolver.call_throws(part);
        let interrupts = throws.as_ref().is_none_or(|listed| listed.iter().any(|kind| context.resolver.index.is_subtype(&kind.erased().name(), INTERRUPTED)));
        if interrupts && part.kind() == "method_invocation" && done_get(context, part) {
            done = true;
        } else if interrupts {
            other = true;
        }
    }));
    done && !other
}

/// The loop the `try` sits directly in, before any method, lambda or class boundary.
fn loop_around<'t>(attempt: Node<'t>) -> Option<Node<'t>> {
    let holder = parent(attempt)?;
    let holder = if holder.kind() == "block" { parent(holder)? } else { holder };
    LOOPS.contains(&holder.kind()).then_some(holder)
}

/// A `volatile boolean` field: a stop flag, not a reference to a collaborator.
fn flag_field(context: &Context, field: Node) -> bool {
    field.kind() == "field_declaration" && has_modifier(field, "volatile") && field.child_by_field_name("type").is_some_and(|kind| context.text(kind) == "boolean")
}

fn volatile_field(context: &Context, name: &str, from: Node) -> bool {
    let Some(body) = std::iter::successors(parent(from), |at| parent(*at)).find(|at| at.kind() == "class_body") else { return false };
    children(body).into_iter().filter(|member| flag_field(context, *member)).any(|field| {
        named_children(field).into_iter().any(|part| part.kind() == "variable_declarator" && part.child_by_field_name("name").is_some_and(|written| context.text(written) == name))
    })
}

/// What stops the loop around the catch.
enum Stop {
    /// The interrupt flag, which the catch clears.
    Interrupt,
    /// A volatile boolean or atomic stop flag of its own: the loop runs on until someone sets it.
    Flag,
    /// Nothing: `while (true)` or `for (;;)`.
    Never,
    /// Running out of items.
    Items,
    Other,
}

fn stop_of(context: &Context, around: Node) -> Stop {
    if around.kind() == "enhanced_for_statement" {
        return Stop::Items;
    }
    let Some(condition) = around.child_by_field_name("condition") else { return Stop::Never };
    let (mut interrupt, mut flag) = (false, false);
    walk(condition, |part| {
        interrupt |= called(part, context, "isInterrupted", 0) || called(part, context, "interrupted", 0);
        let atomic = called(part, context, "get", 0)
            && part.child_by_field_name("object").and_then(|object| context.resolver.type_of(object)).is_some_and(|kind| kind.erased().name() == "java.util.concurrent.atomic.AtomicBoolean");
        let field = match part.kind() {
            "identifier" => match super::vars::named(context, part) {
                Some(super::vars::Named::Variable(declarator)) => parent(declarator).is_some_and(|field| flag_field(context, field)),
                Some(super::vars::Named::Other(_)) => false,
                None => volatile_field(context, context.text(part), part),
            },
            "field_access" => part.child_by_field_name("object").is_some_and(|object| object.kind() == "this")
                && part.child_by_field_name("field").is_some_and(|name| volatile_field(context, context.text(name), part)),
            _ => false,
        };
        flag |= atomic || field;
    });
    let text = context.text(condition).trim_matches(|c: char| c == '(' || c == ')' || c.is_whitespace());
    if interrupt {
        Stop::Interrupt
    } else if flag {
        Stop::Flag
    } else if text == "true" {
        Stop::Never
    } else if around.kind() == "for_statement" {
        Stop::Items
    } else {
        Stop::Other
    }
}

/// The interrupt ended the loop of a `Thread`'s own `run()`, and the thread ends with the catch. A `Runnable`'s `run()`
/// may be called by code that carries on, so it does not count.
fn ends_run_loop(context: &Context, attempt: Node, block: Node) -> bool {
    let method = std::iter::successors(parent(attempt), |at| parent(*at)).find(|at| BOUNDARIES.contains(&at.kind()));
    let Some(method) = method.filter(|method| method.kind() == "method_declaration") else { return false };
    let runs = method.child_by_field_name("name").is_some_and(|name| context.text(name) == "run")
        && method.child_by_field_name("parameters").is_some_and(|list| named_children(list).is_empty());
    let class = enclosing_type(context.file, context.resolver.scope, method);
    let thread = class.is_some_and(|name| context.resolver.index.is_subtype(&name, "java.lang.Thread"));
    let mut looped = false;
    if let Some(body) = attempt.child_by_field_name("body") {
        walk(body, |part| looped |= LOOPS.contains(&part.kind()));
    }
    let body = method.child_by_field_name("body");
    let ends_body = |node: Node| body.and_then(|body| statements(body).last().copied()).is_some_and(|last| last.id() == node.id());
    let handler = statements(block).last().copied();
    let returns = handler.is_some_and(|last| last.kind() == "return_statement");
    let breaks = handler.is_some_and(|last| last.kind() == "break_statement" && named_children(last).is_empty());
    // The usual idiom: the `try` inside the loop of `run()`, and the catch returns or breaks out of a loop that ends it.
    let around = loop_around(attempt).filter(|around| parent(*around).zip(body).is_some_and(|(holder, body)| holder.id() == body.id()));
    let inside = around.is_some_and(|around| returns || (breaks && ends_body(around)));
    runs && thread && ((looped && (ends_body(attempt) || returns)) || inside)
}

/// The catch block ends by leaving the loop it sits in, so no loop runs on after it.
fn leaves(block: Node) -> bool {
    statements(block).last().is_some_and(|last| matches!(last.kind(), "return_statement" | "break_statement" | "throw_statement"))
}

/// Why losing the interrupt here costs nothing, or what it costs, as a sentence to add.
fn consequence(context: &Context, attempt: Node, block: Node) -> Option<&'static str> {
    let stop = loop_around(attempt).map(|around| stop_of(context, around));
    let stays = !leaves(block);
    // Cancelling other work does not restore the flag a loop on the interrupt flag reads, so that loop spins on.
    let spins = stays && matches!(stop, Some(Stop::Interrupt));
    if (!spins && cancels(context, block)) || waits_on_done_only(context, attempt) || ends_run_loop(context, attempt, block) {
        return None;
    }
    if !stays {
        return Some("");
    }
    match stop {
        Some(Stop::Flag) => Some(OWN_FLAG),
        Some(Stop::Interrupt) => Some(STOPS_ON_FLAG),
        Some(Stop::Never) => Some(ENDLESS),
        Some(Stop::Items) => Some(ITEMS),
        Some(Stop::Other) | None => Some(""),
    }
}

fn attempt(context: &Context, node: Node) {
    let index = context.resolver.index;
    for clause in children(node).into_iter().filter(|part| part.kind() == "catch_clause") {
        let Some(parameter) = children(clause).into_iter().find(|part| part.kind() == "catch_formal_parameter") else { return };
        let written = children(parameter).into_iter().filter(|part| part.kind() == "catch_type").flat_map(named_children);
        let caught: Vec<Option<String>> = written.map(|kind| context.resolver.type_node(kind).map(|kind| kind.erased().name())).collect();
        if caught.iter().any(|kind| kind.as_ref().is_none_or(|kind| index.is_subtype(kind, INTERRUPTED))) {
            return;
        }
        if !caught.iter().flatten().any(|kind| index.is_subtype(INTERRUPTED, kind)) {
            continue;
        }
        let Some(thrown) = thrown_in_try(context, node) else { return };
        let name = parameter.child_by_field_name("name").map(|name| context.text(name)).unwrap_or_default();
        let Some(block) = clause.child_by_field_name("body") else { return };
        if thrown.iter().any(|kind| index.is_subtype(kind, INTERRUPTED))
            && !checks_interruption(context, block)
            && !(rethrown(context, clause, name) && declares_interruption(context, clause))
            && !context.suppressed(NAME, parameter)
        {
            let Some(extra) = consequence(context, node, block) else { return };
            let message = if extra.is_empty() { CAUGHT.to_string() } else { format!("{CAUGHT} {extra}") };
            context.report_fixed(NAME, clause, clause.start_byte(), &message, &[restoring(clause, name)]);
            return;
        }
    }
}

pub fn interrupted_exception_swallowed(context: &Context, node: Node) {
    if matches!(node.kind(), "try_statement" | "try_with_resources_statement") {
        attempt(context, node);
    }
}
