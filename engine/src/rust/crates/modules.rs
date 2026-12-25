//! The module tree of one crate, read from its root down as lookups need it: `mod a;` is `a.rs` or `a/mod.rs` in
//! the folder of the declaring module, `#[path = ".."]` names the file from the declaring file's folder, and inline
//! `mod a { .. }` (nested too) lives in the same file. A module file is read once, the first time a lookup walks into
//! it, from the parse the run holds when the file is one of its own; the file a rule checks is placed by its path and
//! checked against its parent's declaration only.
use super::scope::{self, Scope};
use super::{DEPTH, normal};
use crate::engine::source::{SourceFile, named_children};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tree_sitter::Node;

pub struct Crate {
    /// The root file: `src/lib.rs`, `src/main.rs`, a binary, test, example, bench or the build script.
    pub root: PathBuf,
    /// Each module asked for so far by its path in the crate; `None` when the tree does not reach it.
    modules: Mutex<HashMap<Vec<String>, Option<Arc<Module>>>>,
}

pub struct Module {
    /// The file that holds the module: its own, or for an inline module the one it is written in.
    pub file: PathBuf,
    pub scope: Arc<Scope>,
    children: HashMap<String, Child>,
}

enum Child {
    Inline(Arc<Module>),
    File { file: PathBuf, folder: PathBuf },
}

/// Where the modules a module declares live: `folder` for `mod a;` (`a.rs`, `a/mod.rs`), `base` for `#[path]`.
struct Folders {
    folder: PathBuf,
    base: PathBuf,
}

impl Crate {
    pub fn new(root: PathBuf) -> Crate {
        Crate {
            root,
            modules: Mutex::default(),
        }
    }

    /// The module at a path of the crate, `[]` for the root.
    pub fn module(&self, path: &[String]) -> Option<Arc<Module>> {
        if let Some(known) = self.modules.lock().expect("module cache").get(path) {
            return known.clone();
        }
        let found = match path.split_last() {
            None => load(
                &self.root,
                self.root.parent().map(Path::to_path_buf).unwrap_or_default(),
            ),
            Some((name, outer)) => match self.module(outer)?.children.get(name)? {
                Child::Inline(inline) => Some(inline.clone()),
                Child::File { file, folder } => load(file, folder.clone()),
            },
        };
        self.modules
            .lock()
            .expect("module cache")
            .insert(path.to_vec(), found.clone());
        found
    }

    /// The module path of a file of the crate: the one its place in the folders gives (`a/b.rs` and `a/b/mod.rs` are
    /// `a::b`) when its parent module declares it there, else a search of the whole tree (for `#[path]`).
    pub fn locate(&self, file: &Path) -> Option<Vec<String>> {
        if file == self.root {
            return Some(Vec::new());
        }
        let relative = file.strip_prefix(self.root.parent()?).ok()?;
        let mut path: Vec<String> = relative
            .with_extension("")
            .iter()
            .map(|part| part.to_string_lossy().into_owned())
            .collect();
        if path.last().is_some_and(|last| last == "mod") {
            path.pop();
        }
        if self.declares(&path, file) {
            return Some(path);
        }
        let mut searched = Vec::new();
        self.search(&mut searched, file, 0).then_some(searched)
    }

    /// Whether the module above `path` declares its last part as the file.
    fn declares(&self, path: &[String], file: &Path) -> bool {
        let Some((name, outer)) = path.split_last() else {
            return false;
        };
        self.module(outer).is_some_and(
            |module| matches!(module.children.get(name), Some(Child::File { file: declared, .. }) if declared == file),
        )
    }

    /// Depth-first through the declared modules for the one whose file is `file`; `path` ends as its module path.
    fn search(&self, path: &mut Vec<String>, file: &Path, depth: usize) -> bool {
        let Some(module) = self.module(path).filter(|_| depth < DEPTH) else {
            return false;
        };
        for (name, child) in &module.children {
            path.push(name.clone());
            let declared = matches!(child, Child::File { file: declared, .. } if declared == file);
            if declared || self.search(path, file, depth + 1) {
                return true;
            }
            path.pop();
        }
        false
    }
}

/// A module file, parsed: its scope and the modules it declares. Modules a file reached by `#[path]` declares sit
/// in the folder of that file, as for `mod.rs`.
fn load(file: &Path, folder: PathBuf) -> Option<Arc<Module>> {
    let base = file.parent().map(Path::to_path_buf).unwrap_or_default();
    let folders = Folders { folder, base };
    let read = |source: &SourceFile| summary(source, source.tree.root_node(), &folders);
    crate::rust::context::parsed(file, read).map(Arc::new)
}

fn summary(source: &SourceFile, holder: Node, folders: &Folders) -> Module {
    let mut children = HashMap::new();
    for item in named_children(holder)
        .into_iter()
        .filter(|item| item.kind() == "mod_item")
    {
        let Some(name) = item
            .child_by_field_name("name")
            .map(|name| scope::plain(source.text_of(name)))
        else {
            continue;
        };
        let child = match item.child_by_field_name("body") {
            Some(body) => {
                let folder = folders.folder.join(&name);
                Some(Child::Inline(Arc::new(summary(
                    source,
                    body,
                    &Folders {
                        base: folder.clone(),
                        folder,
                    },
                ))))
            }
            None => declared_file(folders, &name, path_attribute(&crate::rust::attributes(source, item))),
        };
        if let Some(child) = child {
            children.entry(name).or_insert(child);
        }
    }
    Module {
        file: normal(Path::new(&source.path)),
        scope: Arc::new(scope::of(source, holder)),
        children,
    }
}

/// The file `mod name;` loads: the `#[path]` one, else `name.rs` or `name/mod.rs`, whichever exists.
fn declared_file(folders: &Folders, name: &str, written: Option<String>) -> Option<Child> {
    if let Some(written) = written {
        let file = normal(&folders.base.join(written));
        let folder = file.parent().map(Path::to_path_buf).unwrap_or_default();
        return Some(Child::File { file, folder });
    }
    let folder = folders.folder.join(name);
    let candidates = [folders.folder.join(format!("{name}.rs")), folder.join("mod.rs")];
    candidates
        .into_iter()
        .find(|file| file.is_file())
        .map(|file| Child::File {
            file: normal(&file),
            folder,
        })
}

/// The file a `#[path = ".."]` attribute names.
fn path_attribute(attributes: &[&str]) -> Option<String> {
    attributes.iter().find_map(|attribute| {
        let inner = attribute
            .trim_start_matches('#')
            .trim_start_matches('[')
            .trim_end_matches(']')
            .trim();
        let value = inner.strip_prefix("path")?.trim_start().strip_prefix('=')?.trim();
        value.strip_prefix('"')?.strip_suffix('"').map(str::to_string)
    })
}
