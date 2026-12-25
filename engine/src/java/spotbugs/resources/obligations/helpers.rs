//! A static or private helper of the file that closes the `AutoCloseable` it is handed, which SpotBugs does not follow:
//! `close()` on the parameter as the first statement of each block around it, under no condition but `!= null`, so
//! nothing runs before it that could leave or swap the value. Every method of the file with the call's name and
//! argument count in the declaring class has to close it, so no overload is taken for another.
use super::super::super::Context;
use crate::engine::source::{named_children, walk};
use crate::java::helpers::has_modifier;
use crate::java::types::scope::enclosing_types;
use tree_sitter::Node;

fn parameters(method: Node) -> Vec<Node> {
    let list = method
        .child_by_field_name("parameters")
        .map(named_children)
        .unwrap_or_default();
    list.into_iter()
        .filter(|part| part.kind() == "formal_parameter")
        .collect()
}

fn not_null(context: &Context, test: Node, name: &str) -> bool {
    let test = named_children(test).first().copied().unwrap_or(test);
    let side = |field: &str| test.child_by_field_name(field).map(|part| context.text(part));
    let pair = (side("left"), side("right"));
    test.child_by_field_name("operator")
        .is_some_and(|operator| context.text(operator) == "!=")
        && (pair == (Some(name), Some("null")) || pair == (Some("null"), Some(name)))
}

fn first(block: Node, child: Node) -> bool {
    named_children(block)
        .into_iter()
        .find(|part| !part.kind().ends_with("comment"))
        .is_some_and(|part| part.id() == child.id())
}

/// Whether the close runs whenever the body does, unless the parameter is `null`.
fn always(context: &Context, close: Node, body: Node, name: &str) -> bool {
    let mut at = close;
    while at.id() != body.id() {
        let Some(up) = at.parent() else { return false };
        let runs = match up.kind() {
            "block" => first(up, at),
            "if_statement" => {
                let then = up
                    .child_by_field_name("consequence")
                    .is_some_and(|then| then.id() == at.id());
                then && up
                    .child_by_field_name("condition")
                    .is_some_and(|test| not_null(context, test, name))
            }
            "expression_statement" | "try_statement" | "finally_clause" => true,
            _ => false,
        };
        if !runs {
            return false;
        }
        at = up;
    }
    true
}

fn closes_parameter(context: &Context, method: Node, position: usize) -> bool {
    let named = parameters(method)
        .get(position)
        .and_then(|parameter| parameter.child_by_field_name("name"));
    let (Some(name), Some(body)) = (named.map(|name| context.text(name)), method.child_by_field_name("body")) else {
        return false;
    };
    let mut closed = false;
    walk(body, |part| {
        if part.kind() != "method_invocation"
            || part
                .child_by_field_name("name")
                .is_none_or(|called| context.text(called) != "close")
        {
            return;
        }
        let on = part
            .child_by_field_name("object")
            .is_some_and(|object| object.kind() == "identifier" && context.text(object) == name);
        closed |= on && always(context, part, body, name);
    });
    closed
}

pub fn closes(context: &Context, call: Node, position: usize) -> bool {
    let Some(called) = context.resolver.resolve_call(call) else {
        return false;
    };
    let Some(name) = call.child_by_field_name("name").map(|name| context.text(name)) else {
        return false;
    };
    let mut declared = Vec::new();
    walk(context.file.tree.root_node(), |node| {
        let named = node.kind() == "method_declaration"
            && node
                .child_by_field_name("name")
                .is_some_and(|own| context.text(own) == name);
        if named
            && parameters(node).len() == called.method.parameters.len()
            && enclosing_types(context.resolver.scope, node).first() == Some(&called.declaring)
        {
            declared.push(node);
        }
    });
    let fixed = |method: &Node| has_modifier(*method, "static") || has_modifier(*method, "private");
    !declared.is_empty()
        && declared
            .iter()
            .all(|method| fixed(method) && closes_parameter(context, *method, position))
}
