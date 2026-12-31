//! ErrorMessageExposureDetector, measured on test code: each call of `printStackTrace` with a writer or a stream is
//! INFORMATION_EXPOSURE_THROUGH_AN_ERROR_MESSAGE, priority 2, when the written type of the exception is one of `TYPES`;
//! an exception of any other type is not looked at, nor is `super.printStackTrace(w)`. What it writes to must be a
//! `PrintWriter` or `PrintStream` by the type the bytecode shows, not a subclass (`Written`). `printStackTrace()` is
//! priority 3, below what a run reports. Once per line and method.
//!
//! The hardened engine leaves out a stack trace that goes to `System.out` or `System.err`, and one that goes into a
//! `StringWriter` or `ByteArrayOutputStream` in a method that has no servlet response to send the text with.
use super::super::idioms::Compiled;
use super::super::idioms::encoding::written_owner;
use super::super::taint::lines::line as invoke_line;
use super::super::{Context, hardened, place};
use super::written::Written;
use crate::java::flow::cfg::unwrap;
use crate::java::helpers::arguments;
use crate::java::types::model::Type;
use tree_sitter::Node;

pub const PATTERN: &str = "INFORMATION_EXPOSURE_THROUGH_AN_ERROR_MESSAGE";
/// The exception types it looks at, found by a lab run over every exception class of the JDK.
const TYPES: &[&str] = &[
    "java.io.FileNotFoundException",
    "java.lang.Error",
    "java.lang.Exception",
    "java.lang.OutOfMemoryError",
    "java.lang.StackOverflowError",
    "java.lang.Throwable",
    "java.net.BindException",
    "java.sql.SQLException",
    "java.util.ConcurrentModificationException",
    "java.util.MissingResourceException",
    "java.util.jar.JarException",
    "javax.naming.InsufficientResourcesException",
];
pub const MARKS: &[&str] = &["printStackTrace"];
const TARGETS: &[&str] = &["java.io.PrintStream", "java.io.PrintWriter"];
const MEMORY: &[&str] = &["java.io.StringWriter", "java.io.ByteArrayOutputStream"];

fn exposes<'a>(context: &Context<'a>, own: &str, method: &Compiled<'a>, node: Node) -> bool {
    node.kind() == "method_invocation"
        && node
            .child_by_field_name("name")
            .is_some_and(|name| context.text(name) == "printStackTrace")
        && node
            .child_by_field_name("object")
            .is_none_or(|object| object.kind() != "super")
        && arguments(node).first().is_some_and(|target| {
            let kind = Written::new(context, method).of(*target);
            kind.is_none_or(|kind| kind == Type::Null || TARGETS.contains(&kind.name().as_ref()))
        })
        && written_owner(context, own, node).is_some_and(|owner| TYPES.contains(&owner.as_str()))
}

/// Whether the method has a response of the servlet API at hand, which can send a trace it wrote to memory.
fn answers(context: &Context, method: &Compiled) -> bool {
    let named = |node: &&Node| node.kind() == "identifier";
    method.nodes.iter().filter(named).any(|node| {
        let kind = context.resolver.type_of(*node);
        kind.is_some_and(|kind| kind.name().contains(".servlet.") && kind.name().ends_with("Response"))
    })
}

/// Whether what is written stays in the program or on its console.
fn stays(context: &Context, method: &Compiled, target: Node) -> bool {
    let target = unwrap(target);
    match target.kind() {
        "field_access" => matches!(context.text(target), "System.out" | "System.err"),
        "object_creation_expression" => arguments(target).first().is_some_and(|inner| {
            let kind = context.resolver.type_of(*inner);
            (kind.is_some_and(|kind| MEMORY.contains(&kind.name().as_ref())) && !answers(context, method))
                || stays(context, method, *inner)
        }),
        "identifier" => {
            let mut made = method.nodes.iter().filter(|node| {
                let place = match node.kind() {
                    "variable_declarator" | "resource" => "name",
                    "assignment_expression" => "left",
                    _ => return false,
                };
                node.child_by_field_name(place)
                    .is_some_and(|name| context.text(name) == context.text(target))
            });
            let value = made.next().and_then(|node| node.child_by_field_name("value"));
            made.next().is_none()
                && value
                    .is_some_and(|value| value.kind() == "object_creation_expression" && stays(context, method, value))
        }
        _ => false,
    }
}

pub fn check<'a>(context: &Context<'a>, own: &str, method: &Compiled<'a>) {
    let mut lines = Vec::new();
    for node in method
        .nodes
        .iter()
        .copied()
        .filter(|node| exposes(context, own, method, *node))
    {
        let line = invoke_line(context, node);
        let kept = hardened()
            && arguments(node)
                .first()
                .is_some_and(|target| stays(context, method, *target));
        if lines.contains(&line) || kept {
            continue;
        }
        lines.push(line);
        let message = "Possible information exposure through an error message".to_string();
        context.report_listed(
            PATTERN,
            node,
            line,
            message,
            place::function(&method.label),
            2,
            Vec::new(),
        );
    }
}
