use crate::engine::source::{SourceFile, named_children};
use crate::rust::crates::{Site, plain};
use tree_sitter::Node;

const FUNCTIONS: &[&str] = &["function_item", "function_signature_item"];
const ITEMS: &[&str] = &[
    "struct_item",
    "enum_item",
    "union_item",
    "trait_item",
    "type_item",
    "const_item",
    "static_item",
];
const MEMBERS: &[&str] = &["function_item", "const_item"];
const BLOCK: &str = "impl_item";

pub fn module_body<'t>(file: &SourceFile, holder: Node<'t>, name: &str) -> Option<Node<'t>> {
    let mut modules = named_children(holder)
        .into_iter()
        .filter(|item| item.kind() == "mod_item");
    modules
        .find(|item| named(file, *item, name))?
        .child_by_field_name("body")
}

fn named(file: &SourceFile, item: Node, name: &str) -> bool {
    item.child_by_field_name("name")
        .is_some_and(|found| plain(file.text_of(found)) == name)
}

pub fn implemented<'f>(file: &'f SourceFile, block: Node) -> Option<&'f str> {
    let kind = block.child_by_field_name("type")?;
    let head = kind
        .child_by_field_name("type")
        .filter(|_| kind.kind() == "generic_type")
        .unwrap_or(kind);
    Some(file.text_of(head))
}

pub fn items<'t>(file: &SourceFile, holder: Node<'t>, site: &Site) -> Vec<Node<'t>> {
    let children = named_children(holder).into_iter();
    match &site.owner {
        Some(owner) => children
            .flat_map(|block| members(file, block, owner, &site.name))
            .collect(),
        None => children.filter(|item| declares(file, *item, &site.name)).collect(),
    }
}

fn declares(file: &SourceFile, item: Node, name: &str) -> bool {
    let declares = ITEMS.contains(&item.kind()) || FUNCTIONS.contains(&item.kind());
    declares && named(file, item, name) || item.kind() == BLOCK && implemented(file, item) == Some(name)
}

fn members<'t>(file: &SourceFile, block: Node<'t>, owner: &str, name: &str) -> Vec<Node<'t>> {
    let inherent = block.kind() == BLOCK && block.child_by_field_name("trait").is_none();
    let body = block
        .child_by_field_name("body")
        .filter(|_| inherent && implemented(file, block) == Some(owner));
    let items = body.map(named_children).unwrap_or_default().into_iter();
    items
        .filter(|item| MEMBERS.contains(&item.kind()) && named(file, *item, name))
        .collect()
}
