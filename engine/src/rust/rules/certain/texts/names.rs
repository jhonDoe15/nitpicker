//! What a name of a constant or a macro stands for, where the source leaves no doubt.
use crate::rust::crates::normal;
use crate::rust::rules::crates::{definition, model_of, resolved};
use crate::rust::rules::support::{View, attributes};
use std::path::{Path, PathBuf};

/// The file and the name of a constant of the project.
pub type Constant = (PathBuf, String);

pub enum Named {
    /// The constant written in a block around the name.
    Here(u32),
    /// A constant of a module.
    Elsewhere(Constant),
}

pub fn is_constant(view: &View, item: u32) -> bool {
    matches!(view.kind(item), "const_item" | "static_item")
}

/// The file a view reads, as the crate model names it.
pub fn file_of(view: &View) -> PathBuf {
    normal(Path::new(&view.file.path))
}

/// Whether an item, a statement or a module around it is built for some targets or features only.
pub fn is_optional(view: &View, item: u32) -> bool {
    let around = std::iter::successors(Some(item), |inner| view.parent(*inner));
    let mut holders = around.filter(|node| *node == item || view.kind(*node) == "mod_item");
    holders.any(|node| attributes(view, node).iter().any(|attribute| attribute.contains("cfg")))
}

fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|letter: char| !(letter == '_' || letter.is_alphanumeric()))
}

/// Whether an import that only some targets or features have may bring the name.
fn imported_by_choice(view: &View, name: &str) -> bool {
    let mut imports = view.all().filter(|node| view.kind(*node) == "use_declaration");
    imports.any(|node| words(view.text(node)).any(|word| word == name) && is_optional(view, node))
}

/// The constant a name reads.
pub fn named(view: &View, node: u32) -> Option<Named> {
    let path = view.text(node);
    let first = path.split("::").next()?;
    let mut around = std::iter::successors(view.parent(node), |inner| view.parent(*inner));
    let in_blocks = around.by_ref().filter(|outer| view.kind(*outer) == "block");
    for item in in_blocks.flat_map(|block| view.children(block)) {
        if view.field(*item, "name").is_none_or(|name| view.text(name) != first) {
            continue;
        }
        let whole = is_constant(view, *item) && first == path && !is_optional(view, *item);
        return whole.then_some(Named::Here(*item));
    }
    if imported_by_choice(view, first) {
        return None;
    }
    let (file, name) = definition(view, &model_of(view.file), node)?;
    Some(Named::Elsewhere((normal(&file), name)))
}

/// Whether a macro call names the macro of the standard library.
pub fn is_standard(view: &View, call: u32) -> bool {
    let Some(name) = view.field(call, "macro").map(|name| view.text(name)) else {
        return false;
    };
    let own = view.all().any(|node| {
        let defined = view.kind(node) == "macro_definition";
        defined
            && view
                .field(node, "name")
                .is_some_and(|defined| view.text(defined) == name)
    });
    let path = resolved(view, call);
    !own && path.is_none_or(|path| ["std::", "core::", "alloc::"].iter().any(|root| path.starts_with(root)))
}
