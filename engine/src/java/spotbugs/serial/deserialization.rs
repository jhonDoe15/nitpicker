//! OBJECT_DESERIALIZATION, rebuilt from what SpotBugs 4.9.8 with FindSecBugs 1.14.0 reports on lab code (no taint
//! involved): each `readObject()` or `readUnshared()` call on an `ObjectInput` (an `ObjectInputStream` or a subclass
//! of it too), at priority 1, once per line and method. A method reference `in::readObject` makes no call of its own,
//! and other readers such as `XMLDecoder.readObject` are no finding. Neither are the calls in a method named
//! `readObject` (whatever its parameters) of a serializable class.
use super::super::{Context, place};
use crate::engine::source::children;
use crate::java::spotbugs::taint::lines;
use std::collections::HashSet;
use tree_sitter::Node;

pub const PATTERNS: &[&str] = &["OBJECT_DESERIALIZATION"];
const READS: &[&str] = &["readObject", "readUnshared"];
const BODIES: &[&str] = &["class_body", "interface_body", "enum_body", "annotation_type_body"];

/// The `readObject` and `readUnshared` calls in a body, in its lambdas too, but not in the types declared in it.
fn calls<'a>(context: &Context, body: Node<'a>) -> Vec<Node<'a>> {
    let mut found = Vec::new();
    let mut pending = vec![body];
    while let Some(node) = pending.pop() {
        if BODIES.contains(&node.kind()) && node != body {
            continue;
        }
        let named = node
            .child_by_field_name("name")
            .is_some_and(|name| READS.contains(&context.text(name)));
        if node.kind() == "method_invocation" && named {
            found.push(node);
        }
        pending.extend(children(node));
    }
    found
}

fn called(context: &Context, node: Node) -> Option<(String, String, bool, usize)> {
    let call = context.resolver.resolve_call(node)?;
    Some((
        call.declaring,
        call.method.name.clone(),
        call.method.is_static,
        call.method.parameters.len(),
    ))
}

/// Reports the `readObject()` and `readUnshared()` calls of a class.
pub fn deserialization(context: &Context, declared: &[Node]) {
    if !context.wants(PATTERNS) || !READS.iter().any(|read| context.file.text.contains(read)) {
        return;
    }
    for class in declared {
        let body = class
            .child_by_field_name("body")
            .or_else(|| children(*class).into_iter().find(|part| part.kind() == "class_body"));
        let Some(body) = body else { continue };
        let serializable = context
            .resolver
            .scope
            .names
            .get(&class.id())
            .is_some_and(|own| context.resolver.index.is_subtype_seen(own, "java.io.Serializable"));
        let mut seen = HashSet::new();
        for node in calls(context, body) {
            let Some((declaring, name, is_static, count)) = called(context, node) else {
                continue;
            };
            if is_static
                || count != 0
                || !READS.contains(&name.as_str())
                || !context
                    .resolver
                    .index
                    .is_subtype_seen(&declaring, "java.io.ObjectInput")
            {
                continue;
            }
            let line = lines::line(context, node);
            for label in place::methods(context, node) {
                let restoring = label
                    .split('(')
                    .next()
                    .is_some_and(|named| named.ends_with(".readObject"));
                if !(serializable && restoring) && seen.insert((line, label.clone())) {
                    let message = format!("Object deserialization is used in {label}");
                    context.report_listed(
                        "OBJECT_DESERIALIZATION",
                        node,
                        line,
                        message,
                        place::function(&label),
                        1,
                        vec![label.clone()],
                    );
                }
            }
        }
    }
}
