use crate::context::state::rust::{Types, base, children, owners, structs};
use crate::engine::source::{SourceFile, ancestor, walk};
use std::collections::{HashMap, HashSet};
use tree_sitter::Node;

#[derive(Default)]
pub struct Index {
    pub types: Types,
    pub ambiguous: HashSet<String>,
}

#[derive(Default)]
struct Seen {
    declared: HashMap<String, usize>,
    ambiguous: HashSet<String>,
    dereferenced: HashSet<String>,
    types: Types,
}

impl Seen {
    fn node(&mut self, file: &SourceFile, node: Node) {
        let text = |field: &str| node.child_by_field_name(field).map(|it| &file.text[it.byte_range()]);
        match node.kind() {
            "type_item" if ancestor(node, &["impl_item", "trait_item"]).is_some() => {}
            "type_parameters" => {
                for child in children(node) {
                    let named = child
                        .child_by_field_name("left")
                        .or_else(|| child.child_by_field_name("name"));
                    let named = named.unwrap_or(child);
                    self.dereferenced.insert(file.text[named.byte_range()].to_string());
                }
            }
            "use_as_clause" | "type_item" => {
                let (from, to) = if node.kind() == "type_item" {
                    ("type", "name")
                } else {
                    ("path", "alias")
                };
                self.ambiguous.extend(
                    [text(from), text(to)]
                        .into_iter()
                        .flatten()
                        .map(|it| base(it).to_string()),
                );
            }
            "enum_variant" => self.ambiguous.extend(text("name").map(str::to_string)),
            "impl_item"
                if file.text[node.byte_range()].contains("fn deref")
                    || text("trait").is_some_and(|it| it.contains("Deref")) =>
            {
                self.dereferenced.extend(text("type").map(|it| base(it).to_string()));
            }
            _ => {}
        }
    }

    fn file(&mut self, file: &SourceFile) {
        let root = file.tree.root_node();
        for item in structs(file, root) {
            let name = owners::name(file, item);
            let derefs = owners::attributes(file, item).iter().any(|it| it.contains("Deref"));
            if derefs {
                self.dereferenced.insert(name.clone());
            }
            *self.declared.entry(name.clone()).or_default() += 1;
            self.types.insert(name, owners::declared_types(file, item));
        }
        walk(root, |node| self.node(file, node));
    }
}

pub fn of<'f>(files: impl Iterator<Item = &'f SourceFile>) -> Index {
    let mut seen = Seen::default();
    files.for_each(|file| seen.file(file));
    let twice = seen
        .declared
        .iter()
        .filter(|(_, count)| **count > 1)
        .map(|(name, _)| name.clone());
    seen.ambiguous.extend(twice);
    let mut types = seen.types;
    types.retain(|name, _| !seen.ambiguous.contains(name) && !seen.dereferenced.contains(name));
    Index {
        types,
        ambiguous: seen.ambiguous,
    }
}
