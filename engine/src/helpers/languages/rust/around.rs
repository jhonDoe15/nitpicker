//! What the items around a function of a Rust file say about it.
use super::{Seen, conditional, public};
use crate::engine::source::SourceFile;
use crate::helpers::Visibility;
use crate::rust::{attributes, is_test};
use tree_sitter::Node;

/// What the items around a function say about it.
pub struct Around<'f> {
    pub visibility: Visibility,
    pub test: bool,
    pub variant: bool,
    pub instance: bool,
    pub owner: Vec<&'f str>,
}

/// Reads the items a function sits in; none for a function in another function.
pub fn around<'f>(file: &'f SourceFile, item: Node, seen: &Seen) -> Option<Around<'f>> {
    let mut found = Around {
        visibility: public(file, item).unwrap_or(Visibility::File),
        test: seen.test_file,
        variant: false,
        instance: false,
        owner: Vec::new(),
    };
    let mut hidden = false;
    let mut at = Some(item);
    while let Some(node) = at {
        let marks = attributes(file, node);
        found.test |= is_test(&marks);
        found.variant |= conditional(&marks);
        match node.kind() {
            "impl_item" => {
                found.instance |= node.child_by_field_name("trait").is_some();
                let kind = node.child_by_field_name("type").map(|kind| file.text_of(kind));
                hidden |= kind.is_some_and(|kind| !seen.public_types.contains(kind.split('<').next().unwrap_or(kind)));
                found.owner.extend(kind);
            }
            "trait_item" => found.instance = true,
            "mod_item" => {
                let name = node.child_by_field_name("name");
                found.owner.extend(name.map(|name| file.text_of(name)));
                if public(file, node).is_none() {
                    hidden |= found.visibility != Visibility::Public;
                    found.visibility = Visibility::File;
                }
            }
            "function_item" if node != item => return None,
            _ => {}
        }
        at = crate::engine::source::parent(node);
    }
    if hidden {
        found.visibility = Visibility::Restricted;
    }
    found.owner.reverse();
    Some(found)
}
