//! The module path of every file that a crate's tree reaches. It is found once per crate, as each file outside the tree
//! or behind a `#[path]` would otherwise walk the whole tree again.
use super::{Child, Crate, Module};
use crate::rust::crates::DEPTH;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub type Places = HashMap<PathBuf, Vec<String>>;

/// A file with the folder of its modules, which together say what lies below it.
type Below = (PathBuf, PathBuf);

struct Walk<'c> {
    held: &'c Crate,
    places: Places,
    /// How deep each file was walked into. A file that declares itself or that many modules name is walked again only
    /// from nearer to the root, where `DEPTH` lets the walk see more.
    walked: HashMap<Below, usize>,
}

impl Crate {
    /// The module path of a file, wherever in the tree it is declared; when it is declared more than once, the first one
    /// that the walk meets, which takes the modules by name.
    pub(super) fn searched(&self, file: &Path) -> Option<Vec<String>> {
        let walked = || {
            let (places, walked) = (Places::new(), HashMap::new());
            let held = self;
            let mut walk = Walk { held, places, walked };
            walk.into_module(&mut Vec::new(), 0);
            walk.places
        };
        self.places.get_or_init(walked).get(file).cloned()
    }
}

impl Walk<'_> {
    fn into_module(&mut self, path: &mut Vec<String>, depth: usize) {
        let Some(module) = self.held.module(path).filter(|_| depth < DEPTH) else {
            return;
        };
        self.children(&module, path, depth);
    }

    fn children(&mut self, module: &Arc<Module>, path: &mut Vec<String>, depth: usize) {
        let mut children: Vec<_> = module.children.iter().collect();
        children.sort_unstable_by_key(|(name, _)| *name);
        for (name, child) in children {
            path.push(name.clone());
            if self.is_new(child, path, depth + 1) {
                self.into_module(path, depth + 1);
            }
            path.pop();
        }
    }

    /// Notes where a file is declared; whether the walk has to go into the module.
    fn is_new(&mut self, child: &Child, path: &[String], depth: usize) -> bool {
        let Child::File { file, folder } = child else {
            return true;
        };
        self.places.entry(file.clone()).or_insert_with(|| path.to_vec());
        let before = self.walked.entry((file.clone(), folder.clone())).or_insert(usize::MAX);
        let nearer = depth < *before;
        *before = depth.min(*before);
        nearer
    }
}
