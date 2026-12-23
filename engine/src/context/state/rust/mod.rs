mod checks;
mod expressions;
mod owners;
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

pub fn of(file: &SourceFile) -> Vec<Declared> {
    let _parents = ParentTable::of(file.tree.root_node());
    let mut structs = Vec::new();
    walk(file.tree.root_node(), |node| {
        if node.kind() == "struct_item" && !owners::tested(file, node) {
            structs.push(node);
        }
    });
    let types: Types =
        structs.iter().map(|item| (owners::name(file, *item), owners::declared_types(file, *item))).collect();
    let around = owners::Around::of(file);
    structs.into_iter().filter_map(|item| owners::declared(file, item, &types, &around)).collect()
}

fn children(node: Node) -> Vec<Node> {
    named_children(node).into_iter().filter(|child| !child.kind().ends_with("comment")).collect()
}
