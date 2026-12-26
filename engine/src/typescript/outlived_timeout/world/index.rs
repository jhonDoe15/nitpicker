//! Which files of the project mention a name.
use super::workspace::Workspace;
use super::written;
use rayon::prelude::*;
use std::collections::HashSet;
use std::hash::{BuildHasher, BuildHasherDefault, DefaultHasher};
use std::path::PathBuf;

pub struct Index {
    files: Vec<(PathBuf, Vec<u32>)>,
    /// The names of the functions that wait for work they are given, as far as they are known.
    pub helpers: HashSet<String>,
    pub workspace: Workspace,
}

fn hash(word: &str) -> u32 {
    BuildHasherDefault::<DefaultHasher>::default().hash_one(word) as u32
}

fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|letter: char| !(letter.is_alphanumeric() || letter == '_' || letter == '$'))
        .filter(|word| word.len() > 1)
}

impl Index {
    pub fn of(files: Vec<PathBuf>) -> Index {
        let read = |file: PathBuf| {
            let text = written(&file)?;
            let mut found: Vec<u32> = words(&text).map(hash).collect::<HashSet<u32>>().into_iter().collect();
            found.sort_unstable();
            Some((file, found))
        };
        let workspace = Workspace::of(&files);
        Index {
            files: files.into_par_iter().filter_map(read).collect(),
            helpers: HashSet::new(),
            workspace,
        }
    }

    pub fn may_help(&self, name: &str) -> bool {
        self.helpers.contains(name)
    }

    /// The files that hold every word of `name`.
    pub fn mentions(&self, name: &str) -> impl Iterator<Item = &PathBuf> {
        let wanted: Vec<u32> = words(name).map(hash).collect();
        let holds = move |found: &[u32]| wanted.iter().all(|word| found.binary_search(word).is_ok());
        self.files
            .iter()
            .filter(move |(_, found)| holds(found))
            .map(|(file, _)| file)
    }
}
