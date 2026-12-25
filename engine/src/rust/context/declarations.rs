use super::shapes::container;
use crate::context::Visibility;
use crate::engine::source::{SourceFile, named_children};
use crate::rust::attributes;
use std::collections::{HashMap, HashSet};
use tree_sitter::Node;

const ENTRY_ATTRIBUTES: &[&str] = &[
    "no_mangle",
    "export_name",
    "proc_macro",
    "proc_macro_derive",
    "proc_macro_attribute",
    "wasm_bindgen",
    "pymethods",
    "napi",
    "pyfunction",
    "command",
    "get",
    "post",
    "put",
    "delete",
    "patch",
    "main",
];

pub fn visibility(file: &SourceFile, item: Node) -> Visibility {
    let written = named_children(item)
        .into_iter()
        .find(|child| child.kind() == "visibility_modifier");
    let text: String = written
        .map(|node| file.text_of(node).split_whitespace().collect())
        .unwrap_or_default();
    match text.as_str() {
        "" | "pub(self)" => Visibility::Hidden,
        "pub" => Visibility::Exported,
        _ => Visibility::Module,
    }
}

pub fn head_name(file: &SourceFile, node: Node) -> Option<String> {
    match node.kind() {
        "type_identifier" | "primitive_type" => Some(file.text_of(node).to_string()),
        "generic_type" => node.child_by_field_name("type").and_then(|base| head_name(file, base)),
        "scoped_type_identifier" => node.child_by_field_name("name").and_then(|name| head_name(file, name)),
        "reference_type" => node.child_by_field_name("type").and_then(|base| head_name(file, base)),
        _ => None,
    }
}

fn attribute_name(attribute: &str) -> &str {
    let inner = attribute
        .trim_start_matches('#')
        .trim_start_matches('!')
        .trim_start_matches('[')
        .trim_start();
    let inner = inner.strip_prefix("unsafe(").unwrap_or(inner);
    let path = inner.split(['(', '=', ']', ')']).next().unwrap_or_default().trim();
    path.rsplit("::").next().unwrap_or(path)
}

pub fn exposed(file: &SourceFile, item: Node) -> bool {
    attributes(file, item)
        .iter()
        .any(|found| ENTRY_ATTRIBUTES.contains(&attribute_name(found)))
}

fn contained(file: &SourceFile, kind: Node, aliases: &HashSet<String>) -> bool {
    head_name(file, kind).is_some_and(|name| container(&name) || aliases.contains(&name))
}

fn wrapped_fields(file: &SourceFile, item: Node, aliases: &HashSet<String>) -> HashSet<String> {
    let Some(body) = item.child_by_field_name("body") else {
        return HashSet::new();
    };
    if body.kind() == "ordered_field_declaration_list" {
        let mut cursor = body.walk();
        return body
            .children_by_field_name("type", &mut cursor)
            .enumerate()
            .filter(|(_, kind)| contained(file, *kind, aliases))
            .map(|(at, _)| at.to_string())
            .collect();
    }
    named_children(body)
        .into_iter()
        .filter(|field| {
            field
                .child_by_field_name("type")
                .is_some_and(|kind| contained(file, kind, aliases))
        })
        .filter_map(|field| field.child_by_field_name("name"))
        .map(|name| file.text_of(name).to_string())
        .collect()
}

pub fn wrappers(file: &SourceFile, holder: Node) -> HashMap<String, HashSet<String>> {
    let items = named_children(holder);
    let mut aliases = HashSet::new();
    for item in items.iter().filter(|item| item.kind() == "type_item") {
        let target = item.child_by_field_name("type");
        if let Some(name) = item.child_by_field_name("name")
            && target.is_some_and(|target| contained(file, target, &aliases))
        {
            aliases.insert(file.text_of(name).to_string());
        }
    }
    items
        .into_iter()
        .filter(|item| item.kind() == "struct_item")
        .filter_map(|item| {
            let name = file.text_of(item.child_by_field_name("name")?).to_string();
            Some((name, wrapped_fields(file, item, &aliases)))
        })
        .collect()
}

pub fn entry(file: &SourceFile, item: Node) -> bool {
    let foreign = named_children(item)
        .into_iter()
        .filter(|child| child.kind() == "function_modifiers")
        .any(|modifiers| file.text_of(modifiers).contains("extern"));
    let main = item
        .child_by_field_name("name")
        .is_some_and(|name| file.text_of(name) == "main");
    exposed(file, item) || foreign || main
}
