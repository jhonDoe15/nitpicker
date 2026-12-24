//! A static or private helper of the file that closes the `AutoCloseable` it is handed, which SpotBugs does not follow:
//! `close()` on the parameter, guarded by nothing but a test of that parameter. Every method of the file with the
//! call's name and argument count in the declaring class has to close it, so no overload is taken for another.
use super::super::super::Context;
use crate::engine::source::{named_children, walk};
use crate::java::helpers::has_modifier;
use crate::java::types::scope::enclosing_types;
use tree_sitter::Node;

fn parameters(method: Node) -> Vec<Node> {
    let list = method.child_by_field_name("parameters").map(named_children).unwrap_or_default();
    list.into_iter().filter(|part| part.kind() == "formal_parameter").collect()
}

/// Whether the close runs whenever the body does, but for a test of the parameter itself.
fn always(context: &Context, close: Node, body: Node, name: &str) -> bool {
    let mut at = close;
    while let Some(up) = at.parent().filter(|up| up.id() != body.id()) {
        let tested = || up.child_by_field_name("condition").is_some_and(|test| mentions(context, test, name));
        match up.kind() {
            "if_statement" if tested() && up.child_by_field_name("consequence").is_some_and(|then| then.id() == at.id()) => {}
            "expression_statement" | "block" | "try_statement" => {}
            _ => return false,
        }
        at = up;
    }
    true
}

fn mentions(context: &Context, node: Node, name: &str) -> bool {
    let mut found = false;
    walk(node, |part| found |= part.kind() == "identifier" && context.text(part) == name);
    found
}

fn closes_parameter(context: &Context, method: Node, position: usize) -> bool {
    let named = parameters(method).get(position).and_then(|parameter| parameter.child_by_field_name("name"));
    let (Some(name), Some(body)) = (named.map(|name| context.text(name)), method.child_by_field_name("body")) else { return false };
    let mut closed = false;
    walk(body, |part| {
        if part.kind() != "method_invocation" || part.child_by_field_name("name").is_none_or(|called| context.text(called) != "close") {
            return;
        }
        let on = part.child_by_field_name("object").is_some_and(|object| object.kind() == "identifier" && context.text(object) == name);
        closed |= on && always(context, part, body, name);
    });
    closed
}

pub fn closes(context: &Context, call: Node, position: usize) -> bool {
    let Some(called) = context.resolver.resolve_call(call) else { return false };
    let Some(name) = call.child_by_field_name("name").map(|name| context.text(name)) else { return false };
    let mut declared = Vec::new();
    walk(context.file.tree.root_node(), |node| {
        let named = node.kind() == "method_declaration" && node.child_by_field_name("name").is_some_and(|own| context.text(own) == name);
        if named && parameters(node).len() == called.method.parameters.len() && enclosing_types(context.resolver.scope, node).first() == Some(&called.declaring) {
            declared.push(node);
        }
    });
    let fixed = |method: &Node| has_modifier(*method, "static") || has_modifier(*method, "private");
    !declared.is_empty() && declared.iter().all(|method| fixed(method) && closes_parameter(context, *method, position))
}
