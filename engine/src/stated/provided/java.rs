use super::Copy;
use super::catalogue::{CATALOGUE, java_key};
use crate::engine::source::{SourceFile, named_children};
use crate::java::helpers::has_modifier;
use crate::stated::facts::Stated;
use tree_sitter::Node;

fn returned(body: Node) -> Option<Node> {
    let statements: Vec<Node> = named_children(body)
        .into_iter()
        .filter(|child| !child.kind().ends_with("comment"))
        .collect();
    let [only] = statements.as_slice() else { return None };
    named_children(*only)
        .first()
        .copied()
        .filter(|_| only.kind() == "return_statement")
}

fn copy(file: &SourceFile, method: Node) -> Option<Copy> {
    let of = |node: Node, field| node.child_by_field_name(field).map(|child| file.text_of(child));
    if !has_modifier(method, "private") || of(method, "type") != Some("boolean") {
        return None;
    }
    let parameters = named_children(method.child_by_field_name("parameters")?);
    let [parameter] = parameters.as_slice() else {
        return None;
    };
    if parameter.kind() != "formal_parameter" || of(*parameter, "type") != Some("String") {
        return None;
    }
    let value = file.text_of(returned(method.child_by_field_name("body")?)?);
    let name = of(method, "name")?;
    let mut hinted = CATALOGUE
        .java
        .iter()
        .enumerate()
        .filter(|(_, it)| it.hinted(value) && it.named(name))
        .peekable();
    hinted.peek()?;
    let key = java_key(of(*parameter, "name")?, value)?;
    let (entry, _) = hinted.find(|(_, it)| it.matches(&key))?;
    let start = method.child_by_field_name("name")?.start_position();
    Some(Copy {
        entry,
        name: name.to_string(),
        line: start.row + 1,
        column: start.column + 1,
    })
}

pub fn read(file: &SourceFile, stated: &mut Stated) {
    let mut pending = vec![file.tree.root_node()];
    while let Some(node) = pending.pop() {
        if node.kind() == "method_declaration" {
            stated.copies.extend(copy(file, node));
        }
        pending.extend(named_children(node));
    }
}
