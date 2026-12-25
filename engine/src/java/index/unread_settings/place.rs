use crate::engine::nodes::sitter::below_root;
use crate::engine::source::walk;
use crate::java::index::settle::binary_name;
use std::path::Path;
use tree_sitter::Node;

pub fn line(source: &Path, owner: &str, field: &str) -> Option<usize> {
    if source.extension().is_none_or(|extension| extension != "java") {
        return None;
    }
    let file = crate::engine::runner::parse(&source.to_path_buf(), &crate::java::Java)?;
    let mut found = None;
    walk(below_root(file.tree.root_node(), "program"), |node| {
        let names = match node.kind() {
            "field_declaration" if binary_name(&file, node) == owner => declared(node),
            "formal_parameter" if is_component(node) && binary_name(&file, node) == owner => {
                node.child_by_field_name("name").into_iter().collect()
            }
            _ => return,
        };
        let name = names.into_iter().find(|name| file.text_of(*name) == field);
        found = found.or(name.map(|name| file.line(name)));
    });
    found
}

fn is_component(node: Node) -> bool {
    node.parent()
        .and_then(|list| list.parent())
        .is_some_and(|above| above.kind() == "record_declaration")
}

fn declared(field: Node<'_>) -> Vec<Node<'_>> {
    let mut cursor = field.walk();
    let declarators = field.children_by_field_name("declarator", &mut cursor);
    declarators
        .filter_map(|declarator| declarator.child_by_field_name("name"))
        .collect()
}
