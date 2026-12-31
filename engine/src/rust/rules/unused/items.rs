//! The `pub` items of a file that only a mention by name can use: no attribute hands them to a macro, a linker or
//! another language.
use super::{ID, kept, names};
use crate::engine::finding::Finding;
use crate::rust::rules::support::{View, attributes, in_test};
use std::collections::HashMap;

const KINDS: &[(&str, &str)] = &[
    ("function_item", "function"),
    ("struct_item", "struct"),
    ("enum_item", "enum"),
    ("union_item", "union"),
    ("trait_item", "trait"),
    ("type_item", "type"),
    ("const_item", "constant"),
    ("static_item", "static"),
];

/// Attributes that leave an item to be used by its name only. Any other one may be a macro that uses it.
const PLAIN: &[&str] = &[
    "must_use",
    "derive",
    "serde",
    "cfg",
    "inline",
    "cold",
    "doc",
    "track_caller",
    "repr",
    "error",
    "deprecated",
    "non_exhaustive",
    "instrument",
    "tracing::instrument",
    "allow",
    "expect",
    "warn",
    "deny",
    "path",
    "macro_use",
    "rustfmt::skip",
    "skip_serializing_none",
    "serde_with::skip_serializing_none",
];

/// Derives that do not register the type anywhere.
const PLAIN_DERIVES: &[&str] = &[
    "Debug",
    "Clone",
    "Copy",
    "PartialEq",
    "Eq",
    "PartialOrd",
    "Ord",
    "Hash",
    "Default",
    "Serialize",
    "Deserialize",
    "Error",
    "Snafu",
];

/// Functions serde calls by these names on the module that `with = ".."` gives.
const CALLED_BY_SERDE: &[&str] = &["serialize", "deserialize"];

const SHORTEST_LIST: usize = 3;

pub struct Item {
    pub name: String,
    /// How often the item names itself.
    pub own: usize,
    pub finding: Finding,
}

/// Whether the file is generated or allows dead code as a whole.
pub fn left_alone(path: &str, text: &str) -> bool {
    crate::stated::facts::is_generated_rust(path, text) || kept::in_text(text)
}

pub fn of(view: &View) -> Vec<Item> {
    let mut lists: HashMap<(u32, &str), usize> = HashMap::new();
    for list in view.all().filter_map(|node| list_of(view, node)) {
        *lists.entry(list).or_default() += 1;
    }
    let listed = |node: u32| list_of(view, node).is_some_and(|list| lists[&list] >= SHORTEST_LIST);
    view.all()
        .filter(|node| !listed(*node))
        .filter_map(|node| item(view, node))
        .collect()
}

/// The module and the type of a constant. Three or more of one type in a module, such as claims or scopes, are the
/// names of a standard, written down whole. `Claim<bool>` and `Claim<String>` are one type here.
fn list_of<'v>(view: &'v View, node: u32) -> Option<(u32, &'v str)> {
    let constant = matches!(view.kind(node), "const_item" | "static_item");
    let written = view.text(view.field(node, "type").filter(|_| constant)?);
    Some((view.parent(node)?, written.split('<').next().unwrap_or(written)))
}

fn item(view: &View, node: u32) -> Option<Item> {
    let (_, what) = KINDS.iter().find(|(kind, _)| *kind == view.kind(node))?;
    let children = view.children(node);
    let public = children
        .iter()
        .any(|child| view.kind(*child) == "visibility_modifier" && view.text(*child) == "pub");
    if !public || !only_used_by_name(view, node) || in_test(view, node) {
        return None;
    }
    let at = view.field(node, "name")?;
    let name = view.text(at).trim_start_matches("r#").to_string();
    if name.starts_with('_') || CALLED_BY_SERDE.contains(&name.as_str()) || is_foreign(view, node) {
        return None;
    }
    let (line, column) = view.place(&view.file.text, view.nodes[at as usize].start);
    let message = format!(
        "Nothing in the repository uses the public {what} `{name}`, and its package is not published. Delete it, or \
         use it where it was meant to be used."
    );
    let finding = Finding {
        file: view.file.path.clone(),
        line,
        column,
        rule: ID.to_string(),
        message,
        symbol: None,
        priority: None,
        arguments: None,
        end: None,
    };
    Some(Item {
        own: names::count(view.text(node), &name),
        name,
        finding,
    })
}

/// Whether the item stands in modules and plain `impl` blocks only, and no attribute on the way may use it.
fn only_used_by_name(view: &View, node: u32) -> bool {
    let mut at = Some(node);
    while let Some(holder) = at {
        let stands = match view.kind(holder) {
            "source_file" | "declaration_list" => true,
            "impl_item" => {
                view.field(holder, "trait").is_none()
                    && has_plain_attributes(view, holder)
                    && is_for_plain_type(view, holder)
            }
            "mod_item" => has_plain_attributes(view, holder),
            _ => holder == node && has_plain_attributes(view, holder),
        };
        if !stands {
            return false;
        }
        at = view.parent(holder);
    }
    true
}

/// Whether no macro acts on the type of the `impl`, as far as the module shows: a derive may call its methods.
fn is_for_plain_type(view: &View, block: u32) -> bool {
    let (Some(written), Some(holder)) = (view.field(block, "type"), view.parent(block)) else {
        return true;
    };
    let name = view.text(written).split('<').next().unwrap_or_default();
    let is_it = |item: &u32| {
        matches!(view.kind(*item), "struct_item" | "enum_item" | "union_item")
            && view.field(*item, "name").is_some_and(|at| view.text(at) == name)
    };
    view.children(holder)
        .iter()
        .copied()
        .filter(is_it)
        .all(|item| has_plain_attributes(view, item))
}

fn is_foreign(view: &View, node: u32) -> bool {
    let modifiers = view
        .children(node)
        .iter()
        .find(|child| view.kind(**child) == "function_modifiers");
    modifiers.is_some_and(|written| view.text(*written).contains("extern"))
}

fn has_plain_attributes(view: &View, node: u32) -> bool {
    attributes(view, node).into_iter().all(is_plain)
}

pub fn is_plain(attribute: &str) -> bool {
    let flat: String = attribute.chars().filter(|letter| !letter.is_whitespace()).collect();
    let inner = flat.trim_start_matches("#[").trim_end_matches(']');
    let name = inner.split(['(', '=']).next().unwrap_or_default();
    let listed = inner[name.len()..].trim_start_matches('(').trim_end_matches(')');
    let mut parts = listed.split(',').filter(|part| !part.is_empty());
    match name {
        "allow" | "expect" => !parts.any(|lint| kept::LINTS.contains(&lint)),
        "derive" => parts.all(|derived| PLAIN_DERIVES.contains(&derived.rsplit("::").next().unwrap_or(derived))),
        _ => PLAIN.contains(&name),
    }
}
