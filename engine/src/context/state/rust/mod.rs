mod checks;
mod expressions;
mod macros;
mod owners;
pub mod project;
mod statements;
mod values;

use super::facts::Open;
use super::facts::{Body, Declared};
use crate::engine::source::{ParentTable, SourceFile, named_children, walk};
use std::collections::{HashMap, HashSet};
use tree_sitter::Node;

type Types = HashMap<String, HashMap<String, String>>;

struct Lower<'f> {
    file: &'f SourceFile,
    owner: String,
    holder: Option<String>,
    fields: Vec<String>,
    types: &'f Types,
    scopes: Vec<HashMap<String, Option<String>>>,
    unstable: HashSet<String>,
    deferred: Vec<Body>,
    method: String,
    opened: HashMap<String, Open>,
    shared: HashSet<String>,
    written: HashSet<String>,
    accounted: HashSet<usize>,
}

impl<'f> Lower<'f> {
    fn implementing(&self) -> bool {
        self.holder.as_ref() == Some(&self.owner)
    }

    fn text(&self, node: Node) -> &'f str {
        let file = self.file;
        &file.text[node.byte_range()]
    }

    fn declare(&mut self, name: &str, declared: Option<String>) {
        if let Some(scope) = self.scopes.last_mut() {
            scope.insert(name.to_string(), declared);
        }
    }

    fn local(&self, name: &str) -> Option<&Option<String>> {
        self.scopes.iter().rev().find_map(|scope| scope.get(name))
    }
}

fn base(written: &str) -> &str {
    let mut plain = written.trim_start_matches('&').trim();
    while let Some(rest) = plain.strip_prefix('\'').and_then(|rest| rest.split_once(' ')) {
        plain = rest.1.trim_start();
    }
    let plain = plain.strip_prefix("mut ").unwrap_or(plain);
    let plain = plain.split('<').next().unwrap_or(plain);
    plain.rsplit("::").next().unwrap_or(plain)
}

fn structs<'t>(file: &SourceFile, root: Node<'t>) -> Vec<Node<'t>> {
    let mut found = Vec::new();
    walk(root, |node| {
        if node.kind() == "struct_item" && !owners::tested(file, node) {
            found.push(node);
        }
    });
    found
}

pub fn of(file: &SourceFile) -> Vec<Declared> {
    let root = file.tree.root_node();
    let _parents = ParentTable::of(root);
    let structs = structs(file, root);
    let types: Types = structs
        .iter()
        .map(|item| (owners::name(file, *item), owners::declared_types(file, *item)))
        .collect();
    let code = owners::code(file, root);
    let children_outside = !owners::outside_modules(file, root).is_empty();
    let reach = owners::Reach {
        kept: &|_| true,
        children_outside,
    };
    structs
        .into_iter()
        .filter_map(|item| {
            let owner = owners::name(file, item);
            let fields = owners::names(file, item).into_iter().map(|(name, _)| name).collect();
            let target = owners::Target {
                owner: &owner,
                fields,
                types: &types,
                foreign: false,
            };
            owners::declared(file, item, &reach, owners::visit(file, target, &code))
        })
        .collect()
}

fn children(node: Node) -> Vec<Node> {
    named_children(node)
        .into_iter()
        .filter(|child| !child.kind().ends_with("comment"))
        .collect()
}
