//! Which monitors a call holds, for the detectors that look at `synchronized` code (SWL_SLEEP_WITH_LOCK_HELD,
//! TLW_TWO_LOCK_WAIT, MWN_MISMATCHED_WAIT and MWN_MISMATCHED_NOTIFY).
//!
//! Measured on SpotBugs 4.9.8: only monitors count, so a `lock()` on a `java.util.concurrent` lock holds nothing.
//! A call holds the lock of each `synchronized` block around it, and the receiver (or the class, for a `static`
//! method) of a `synchronized` method. A lambda, an anonymous class or a local class inside a `synchronized` block
//! is another method and holds nothing of it. Two monitors are the same when they are written the same way, after
//! parentheses and casts, a leading `this.` or `Outer.this.`, and a local variable assigned once, are looked through.
use super::super::{Context, lombok, names};
use crate::engine::source::{ancestor, children, parent, walk};
use crate::java::helpers::{declarators, has_modifier};
use crate::java::types::expr::{Binding, unwrap};
use std::collections::BTreeSet;
use tree_sitter::Node;

/// How many steps a chain of locals that were each assigned from another is followed.
const ALIAS_DEPTH: usize = 4;

/// The monitors held where `call` runs inside `method` (a member, or the lambda that holds the call), each as
/// the name `name` gives it, once.
pub fn held<'a>(context: &Context<'a>, own: &str, method: Node<'a>, call: Node<'a>) -> Vec<String> {
    let mut monitors = BTreeSet::new();
    if method.kind() == "method_declaration" {
        if has_modifier(method, "synchronized") {
            let simple = names::binary(context, own)
                .rsplit(['.', '$'])
                .next()
                .unwrap_or_default()
                .to_string();
            monitors.insert(if has_modifier(method, "static") {
                format!("{simple}.class")
            } else {
                "this".to_string()
            });
        } else if let Some(lock) = lombok_lock(context, method) {
            monitors.insert(lock);
        }
    }
    let mut inside = call;
    let mut current = parent(call);
    while let Some(node) = current {
        if node.id() == method.id() || matches!(node.kind(), "lambda_expression" | "class_body") {
            break;
        }
        if node.kind() == "synchronized_statement"
            && node
                .child_by_field_name("body")
                .is_some_and(|body| body.id() == inside.id())
        {
            if let Some(lock) = node.named_child(0) {
                monitors.insert(name(context, method, lock));
            }
        }
        inside = node;
        current = parent(node);
    }
    monitors.into_iter().collect()
}

/// The field Lombok's `@Synchronized` locks: the one the annotation names, else `$lock` (`$LOCK` for a `static` method).
fn lombok_lock(context: &Context, method: Node) -> Option<String> {
    if !lombok::annotated(context, method, "Synchronized") {
        return None;
    }
    let mut named = None;
    walk(
        children(method).into_iter().find(|part| part.kind() == "modifiers")?,
        |node| {
            if node.kind() == "annotation"
                && node
                    .child_by_field_name("name")
                    .is_some_and(|name| context.text(name).ends_with("Synchronized"))
            {
                walk(node, |part| {
                    if part.kind() == "string_literal" {
                        named = Some(context.text(part).trim_matches('"').to_string());
                    }
                });
            }
        },
    );
    Some(named.unwrap_or_else(|| {
        if has_modifier(method, "static") {
            "$LOCK"
        } else {
            "$lock"
        }
        .to_string()
    }))
}

/// Whether a member's own code has a `synchronized` block, or is a Lombok `@Synchronized` method.
pub fn locks(context: &Context, method: Node, nodes: &[Node]) -> bool {
    nodes.iter().any(|node| node.kind() == "synchronized_statement")
        || (method.kind() == "method_declaration"
            && !has_modifier(method, "synchronized")
            && lombok::annotated(context, method, "Synchronized"))
}

/// How an expression names an object: its text without blanks, parentheses, casts and a leading `this.` or `Outer.this.`; a class
/// literal by its simple name; a local variable that was assigned once by what it was assigned.
pub fn name<'a>(context: &Context<'a>, method: Node<'a>, expression: Node<'a>) -> String {
    let mut expression = plain(expression);
    for _ in 0..ALIAS_DEPTH {
        let local = expression.kind() == "identifier"
            && matches!(
                context.resolver.binding(expression, context.text(expression)),
                Some(Binding::Local(_))
            );
        match local.then(|| assigned_once(context, method, expression)).flatten() {
            Some(value) => expression = plain(value),
            None => break,
        }
    }
    let text = context.text(expression).replace(char::is_whitespace, "");
    // `this.lock` and `Outer.this.lock` are `lock`; `Outer.this` is `this`.
    let text = match text.split_once("this.") {
        Some((before, rest)) if before.is_empty() || before.ends_with('.') => rest.to_string(),
        _ => text.strip_suffix(".this").map_or(text.clone(), |_| "this".to_string()),
    };
    match text.strip_suffix(".class") {
        Some(class) => format!("{}.class", class.rsplit('.').next().unwrap_or(class)),
        None => text,
    }
}

fn plain(mut node: Node) -> Node {
    loop {
        node = unwrap(node);
        match node.kind() {
            "cast_expression" => match node.child_by_field_name("value") {
                Some(value) => node = value,
                None => return node,
            },
            _ => return node,
        }
    }
}

/// What a local variable is set to, when it is declared with a value and never assigned again in the method.
fn assigned_once<'a>(context: &Context<'a>, method: Node<'a>, local: Node<'a>) -> Option<Node<'a>> {
    let wanted = context.text(local);
    let declaration = ancestor(
        local,
        &[
            "lambda_expression",
            "method_declaration",
            "constructor_declaration",
            "static_initializer",
        ],
    )
    .unwrap_or(method);
    let mut value = None;
    let mut declared = 0;
    let mut changed = false;
    walk(declaration, |node| match node.kind() {
        "local_variable_declaration" => {
            for declarator in declarators(node).into_iter().filter(|declarator| {
                declarator
                    .child_by_field_name("name")
                    .is_some_and(|declared| context.text(declared) == wanted)
            }) {
                declared += 1;
                value = declarator.child_by_field_name("value");
            }
        }
        "enhanced_for_statement" | "catch_formal_parameter" | "formal_parameter" | "resource" => {
            changed |= node
                .child_by_field_name("name")
                .is_some_and(|declared| context.text(declared) == wanted);
        }
        "assignment_expression" => {
            changed |= node
                .child_by_field_name("left")
                .is_some_and(|left| left.kind() == "identifier" && context.text(left) == wanted)
        }
        "update_expression" => {
            changed |= crate::engine::source::named_children(node)
                .iter()
                .any(|operand| operand.kind() == "identifier" && context.text(*operand) == wanted)
        }
        _ => {}
    });
    if declared == 1 && !changed { value } else { None }
}

/// Which of `Object`'s monitor methods a call is.
#[derive(Clone, Copy, PartialEq)]
pub enum Monitor {
    Wait,
    Notify,
}

/// `wait(...)`, `notify()` or `notifyAll()`, called on any receiver (SpotBugs goes by the name and signature).
pub fn monitor_call(context: &Context, call: Node) -> Option<Monitor> {
    if call.kind() != "method_invocation" {
        return None;
    }
    let name = context.text(call.child_by_field_name("name")?);
    let arguments = call.child_by_field_name("arguments")?.named_child_count();
    let kind = match (name, arguments) {
        ("wait", 0..=2) => Monitor::Wait,
        ("notify" | "notifyAll", 0) => Monitor::Notify,
        _ => return None,
    };
    context
        .resolver
        .resolve_call(call)
        .is_none_or(|found| found.declaring == "java.lang.Object")
        .then_some(kind)
}

/// The monitor a `wait` or `notify` call is made on, as `name` gives it: `this` when it has no receiver.
pub fn target<'a>(context: &Context<'a>, method: Node<'a>, call: Node<'a>) -> String {
    match call.child_by_field_name("object") {
        Some(object) if object.kind() != "super" => name(context, method, object),
        _ => "this".to_string(),
    }
}

/// The line javac gives a call: the one of its `(`.
pub fn line(context: &Context, call: Node) -> usize {
    call.child_by_field_name("arguments")
        .map_or_else(|| context.line(call), |arguments| context.line(arguments))
}
