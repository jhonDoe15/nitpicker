pub mod declared;
mod project;
mod scopes;
mod values;

pub use declared::generic;
pub use project::Project;
pub use values::{Values, first};

use crate::context::Visibility;
use crate::engine::source::{ParentTable, SourceFile, named_children, parent};
use crate::engine::{self, Language};
use crate::repeated::Reach;
use crate::rust::context::{Listed, visibility};
use crate::rust::crates::{Model, module_name};
use crate::rust::structure::inner_test;
use crate::rust::test_modules::TestModules;
use crate::rust::{Rust, attributes, is_test};
use crate::stated::facts::{is_generated, is_test as is_test_file};
use rayon::prelude::*;
use std::collections::HashMap;
use std::path::Path;
use tree_sitter::Node;

const PASS: &str = "typed";

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Held {
    pub id: String,
    pub wraps: usize,
}

#[derive(Clone)]
pub struct Method {
    pub file: String,
    pub line: usize,
    pub name: String,
    pub exported: bool,
    pub changes: bool,
    pub consumes: bool,
    pub in_trait: bool,
    pub returns: Option<Held>,
}

pub struct Shape {
    pub id: String,
    pub file: String,
    pub line: usize,
    pub name: String,
    pub exported: bool,
    pub fields: HashMap<String, Held>,
}

pub struct Trait {
    pub id: String,
    pub reach: Reach,
    pub changing: Vec<String>,
}

#[derive(Default)]
pub struct Found {
    shapes: Vec<Shape>,
    methods: Vec<(String, Method)>,
    functions: Vec<(String, Option<Held>)>,
    constants: Vec<String>,
    copied: Vec<String>,
    read_through: Vec<String>,
    traits: Vec<Trait>,
}

pub struct Opened<'f> {
    pub file: &'f SourceFile,
    pub shown: &'f str,
    pub model: Model<'f>,
    pub written: bool,
}

pub fn each<T: Send>(files: &[Listed], tests: &TestModules, work: impl Fn(&Opened) -> T + Sync) -> Vec<T> {
    files
        .par_iter()
        .filter(|listed| !tests.holds(&listed.path))
        .filter_map(|listed| {
            let file = listed.file()?;
            let root = file.tree.root_node();
            if !engine::guard::within_limit(&file.tree) || Rust.broken(file) || inner_test(file, root) {
                return None;
            }
            let _parents = ParentTable::of(root);
            let written = !is_test_file(&listed.shown) && !is_generated(&file.text);
            let opened = Opened {
                file,
                shown: &listed.shown,
                model: Model::of(file),
                written,
            };
            engine::guard::file(PASS, &listed.shown, || work(&opened)).ok()
        })
        .collect()
}

pub fn in_test(file: &SourceFile, node: Node) -> bool {
    std::iter::successors(Some(node), |inner| parent(*inner))
        .any(|inner| is_test(&attributes(file, inner)) || (inner.kind() != "block" && inner_test(file, inner)))
}

pub fn module_at(file: &SourceFile, node: Node) -> String {
    let inline: Vec<&str> = std::iter::successors(parent(node), |inner| parent(*inner))
        .filter(|inner| inner.kind() == "mod_item")
        .filter_map(|inner| inner.child_by_field_name("name"))
        .map(|name| file.text_of(name))
        .collect();
    let own = module_name(Path::new(&file.path)).unwrap_or_default();
    inline.iter().rev().fold(own, |path, name| format!("{path}::{name}"))
}

pub fn reach(file: &SourceFile, item: Node) -> Reach {
    let module = module_at(file, item);
    let root = module.split("::").next().unwrap_or_default().to_string();
    let written = named_children(item)
        .into_iter()
        .find(|child| child.kind() == "visibility_modifier");
    let text: String = written
        .map(|node| file.text_of(node).split_whitespace().collect())
        .unwrap_or_default();
    match (visibility(file, item), text.as_str()) {
        (Visibility::Exported, _) => Reach::Everywhere,
        (Visibility::Hidden, _) => Reach::Within(module),
        (_, "pub(crate)") => Reach::Within(root),
        (_, "pub(super)") => Reach::Within(module.rsplit_once("::").map_or(root, |(outer, _)| outer.to_string())),
        _ => Reach::Nowhere,
    }
}
