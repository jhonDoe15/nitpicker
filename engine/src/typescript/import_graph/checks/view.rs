//! The graph as the checks of a project's files read it: without what the project generates or installs.
pub use crate::project::coupling::Edge;
use crate::typescript::import_graph::rules::Reported;
use crate::typescript::import_graph::walk::dependencies::Dependency;
use crate::typescript::runner::layout::roots::{below_root, is_project_root};
use regex::Regex;
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

const DECLARATIONS: &str = ".d.ts";
const TYPE_ONLY: &str = "type-only";

pub static LEFT_OUT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"^(?:dist|build|generated|coverage|reports/quality|target)(?:/|$)",
        r"|(?:^|/)(?:node_modules|\.yarn)(?:/|$)"
    ))
    .expect("the folders of generated and installed files")
});

pub fn is_type_only(dependency: &Dependency) -> bool {
    dependency.pre_compilation_only == Some(true) || dependency.dependency_types.iter().any(|kind| kind == TYPE_ONLY)
}

/// The path without the `./` that a name nothing was found for keeps.
fn plain(path: &str) -> &str {
    path.strip_prefix("./").unwrap_or(path)
}

pub struct Import<'g> {
    pub target: &'g str,
    pub dependency: &'g Dependency,
}

pub struct File<'g> {
    pub source: &'g str,
    pub imports: Vec<Import<'g>>,
}

pub struct View<'g> {
    pub files: Vec<File<'g>>,
}

/// Whether the file is in the source root, and not generated, installed or a declaration.
fn is_within(file: &str, root: &str) -> bool {
    let inside = is_project_root(root) || file == root || below_root(file, root).is_some();
    inside && !file.ends_with(DECLARATIONS) && !LEFT_OUT.is_match(file)
}

impl<'g> View<'g> {
    pub fn new(modules: &[Reported<'g>]) -> View<'g> {
        let import = |dependency: &&'g Dependency| {
            let import = Import {
                target: plain(&dependency.resolved),
                dependency,
            };
            (!LEFT_OUT.is_match(&dependency.resolved)).then_some(import)
        };
        let kept = modules.iter().filter(|module| !LEFT_OUT.is_match(module.source));
        let files = kept.map(|module| File {
            source: plain(module.source),
            imports: module.dependencies.iter().filter_map(import).collect(),
        });
        View { files: files.collect() }
    }

    /// The imports between two files of the source root, each pair once, where it comes first.
    pub fn edges(&self, root: &str) -> Vec<Edge<'g>> {
        let known: HashSet<&str> = self.files.iter().map(|file| file.source).collect();
        let inside: HashSet<&str> = known.into_iter().filter(|file| is_within(file, root)).collect();
        let mut places: HashMap<(&str, &str), usize> = HashMap::new();
        let mut edges: Vec<Edge<'g>> = Vec::new();
        for file in self.files.iter().filter(|file| inside.contains(file.source)) {
            for import in file.imports.iter().filter(|import| inside.contains(import.target)) {
                let type_only = is_type_only(import.dependency);
                let place = *places.entry((file.source, import.target)).or_insert_with(|| {
                    edges.push(Edge {
                        source: file.source,
                        target: import.target,
                        type_only,
                    });
                    edges.len() - 1
                });
                edges[place].type_only &= type_only;
            }
        }
        edges
    }
}
