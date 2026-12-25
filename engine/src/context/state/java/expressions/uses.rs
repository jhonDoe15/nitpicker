//! How a method uses its names: the parameters it only stores, and what it tests before acting.
use crate::engine::source::{SourceFile, named_children, parent, walk};
use std::collections::BTreeSet;
use tree_sitter::Node;

const CHECKING: &[&str] = &["check", "require", "validate", "verify", "assert", "ensure"];

fn text<'f>(file: &'f SourceFile, node: Node) -> &'f str {
    &file.text[node.byte_range()]
}

fn is_field(node: Node, field: &str) -> bool {
    parent(node)
        .and_then(|holder| holder.child_by_field_name(field))
        .is_some_and(|child| child.id() == node.id())
}

fn stored(node: Node) -> bool {
    let assigned = parent(node).is_some_and(|holder| holder.kind() == "assignment_expression");
    assigned && is_field(node, "right")
}

/// The parameters whose every use in the body is as the value of an assignment.
pub fn plain_parameters(file: &SourceFile, item: Node, block: Node) -> Vec<String> {
    let Some(parameters) = item.child_by_field_name("parameters") else {
        return Vec::new();
    };
    let mut plain: BTreeSet<&str> = named_children(parameters)
        .into_iter()
        .filter_map(|parameter| parameter.child_by_field_name("name"))
        .map(|name| text(file, name))
        .collect();
    walk(block, |node| {
        let member = parent(node).is_some_and(|holder| holder.kind() == "field_access") && is_field(node, "field");
        if node.kind() == "identifier" && !member && !stored(node) {
            plain.remove(text(file, node));
        }
    });
    plain.into_iter().map(str::to_string).collect()
}

fn mentioned(file: &SourceFile, tested: Node, out: &mut BTreeSet<String>) {
    walk(tested, |node| {
        if node.kind() != "identifier" {
            return;
        }
        let name = text(file, node);
        out.insert(name.to_string());
        let getter = name.strip_prefix("get").or_else(|| name.strip_prefix("is"));
        if let Some(property) = getter.filter(|rest| rest.starts_with(char::is_uppercase)) {
            out.insert(format!("{}{}", property[..1].to_lowercase(), &property[1..]));
        }
    });
}

/// The names that appear in a condition, an assertion or an argument of a checking call.
pub fn tested(file: &SourceFile, block: Node) -> Vec<String> {
    let mut out = BTreeSet::new();
    walk(block, |node| match node.kind() {
        "if_statement" | "while_statement" | "do_statement" | "for_statement" | "ternary_expression" => {
            node.child_by_field_name("condition")
                .into_iter()
                .for_each(|it| mentioned(file, it, &mut out));
        }
        "switch_expression" => {
            node.child_by_field_name("condition")
                .into_iter()
                .for_each(|it| mentioned(file, it, &mut out));
        }
        "assert_statement" => mentioned(file, node, &mut out),
        "method_invocation" => {
            let called = node.child_by_field_name("name").map_or("", |name| text(file, name));
            if CHECKING.iter().any(|start| called.starts_with(start)) {
                node.child_by_field_name("arguments")
                    .into_iter()
                    .for_each(|it| mentioned(file, it, &mut out));
            }
        }
        _ => {}
    });
    out.into_iter().collect()
}
