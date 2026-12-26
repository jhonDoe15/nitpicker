//! A formatted string that goes into a file through a `Writer` or `Files` keeps `\n` (#4255): generated sources and
//! configuration files need LF line endings on every platform, where `%n` would write CRLF on Windows.
use super::super::Context;
use crate::engine::source::{ancestor, parent, walk};
use tree_sitter::Node;

/// Writers whose text usually ends up on a console, a response or in memory, not in a file.
const NOT_FILES: &[&str] = &["java.io.PrintWriter", "java.io.StringWriter", "java.io.CharArrayWriter"];

fn operator<'a>(context: &'a Context, node: Node) -> Option<&'a str> {
    node.child_by_field_name("operator")
        .map(|operator| context.text(operator))
}

/// The call that receives the formatted string, through concatenation and `getBytes`.
fn receiver<'t>(context: &Context, node: Node<'t>) -> Option<Node<'t>> {
    let mut value = node;
    loop {
        let holder = parent(value)?;
        match holder.kind() {
            "parenthesized_expression" => value = holder,
            "binary_expression" if operator(context, holder) == Some("+") => value = holder,
            "method_invocation"
                if holder
                    .child_by_field_name("name")
                    .is_some_and(|name| context.text(name) == "getBytes") =>
            {
                value = holder;
            }
            "argument_list" => return parent(holder).filter(|call| call.kind() == "method_invocation"),
            _ => return None,
        }
    }
}

/// Whether a writer is, or was declared or assigned around, `System.out` or `System.err`.
fn console(context: &Context, object: Node) -> bool {
    let streams = |node: Node| {
        let mut found = false;
        walk(node, |part| {
            found |= part.kind() == "field_access" && matches!(context.text(part), "System.out" | "System.err");
        });
        found
    };
    if streams(object) {
        return true;
    }
    let Some(body) = ancestor(object, &["method_declaration", "constructor_declaration", "class_body"]) else {
        return false;
    };
    let name = context.text(object);
    let mut wrapped = false;
    walk(body, |part| {
        let (target, value) = match part.kind() {
            "variable_declarator" | "resource" => (part.child_by_field_name("name"), part.child_by_field_name("value")),
            "assignment_expression" => (part.child_by_field_name("left"), part.child_by_field_name("right")),
            _ => (None, None),
        };
        wrapped |= target.is_some_and(|target| context.text(target) == name) && value.is_some_and(streams);
    });
    wrapped
}

/// Whether the call is handed the text to put into a file.
pub fn into_file(context: &Context, format: Node) -> bool {
    let Some(call) = receiver(context, format) else {
        return false;
    };
    let Some(name) = call.child_by_field_name("name").map(|name| context.text(name)) else {
        return false;
    };
    let Some(resolved) = context.resolver.resolve_call(call) else {
        return false;
    };
    if resolved.declaring == "java.nio.file.Files" {
        return matches!(name, "writeString" | "write");
    }
    if !matches!(name, "write" | "append") {
        return false;
    }
    let Some(object) = call.child_by_field_name("object") else {
        return false;
    };
    let index = context.resolver.index;
    let writer = context.resolver.type_of(object).map(|kind| kind.erased().name());
    writer.is_some_and(|class| {
        let is = |of: &str| class == *of || index.is_subtype(&class, of);
        !console(context, object) && is("java.io.Writer") && !NOT_FILES.iter().any(|excluded| is(excluded))
    })
}
