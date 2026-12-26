//! What the rule families of one request share about their class path entries.
use super::super::TypeIndex;
use super::{Archived, canonical};
use rustc_hash::FxHashMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

/// What the first rule family of a request learned about its class path entries: their canonical paths and their
/// listings. The families of one request ask the file system once; the next request asks again, because the build may
/// have written an entry in between. The keys are the paths as written: `a.jar/` equals `a.jar` as a path, but only one
/// of them can be opened.
#[derive(Default)]
pub struct Looked {
    canonical: Mutex<FxHashMap<OsString, PathBuf>>,
    listed: Mutex<FxHashMap<(OsString, bool), Arc<Archived>>>,
}

impl TypeIndex {
    /// An empty index that shares what is known about the entries.
    pub fn sharing(looked: Arc<Looked>) -> TypeIndex {
        TypeIndex {
            looked,
            ..TypeIndex::default()
        }
    }
}

impl Looked {
    pub(in super::super) fn canonical(&self, path: &Path) -> PathBuf {
        known_or(&self.canonical, path.into(), || canonical(path))
    }

    pub(in super::super) fn listed(
        &self,
        path: &Path,
        jdk: bool,
        list: impl FnOnce() -> Arc<Archived>,
    ) -> Arc<Archived> {
        known_or(&self.listed, (path.into(), jdk), list)
    }
}

/// The answer kept under `key`, else the one `ask` gives. Two threads may ask at the same time: both get the first
/// answer kept.
fn known_or<K: Eq + std::hash::Hash, T: Clone>(kept: &Mutex<FxHashMap<K, T>>, key: K, ask: impl FnOnce() -> T) -> T {
    let lock = || kept.lock().unwrap_or_else(PoisonError::into_inner);
    let known = lock().get(&key).cloned();
    known.unwrap_or_else(|| {
        let found = ask();
        lock().entry(key).or_insert(found).clone()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_entry_is_listed_once_for_the_class_path_and_once_for_the_jdk() {
        let looked = Looked::default();
        let list = |jdk| looked.listed(Path::new("a.jar"), jdk, Arc::default);
        assert!(Arc::ptr_eq(&list(false), &list(false)));
        assert!(!Arc::ptr_eq(&list(false), &list(true)));
    }

    #[test]
    fn an_entry_written_with_a_slash_is_another_one() {
        let looked = Looked::default();
        let list = |path: &str| looked.listed(Path::new(path), false, Arc::default);
        assert!(!Arc::ptr_eq(&list("a.jar/"), &list("a.jar")));
    }

    #[test]
    fn a_missing_entry_keeps_its_path_as_written() {
        let missing = Path::new("no-such-folder/../a.jar");
        assert_eq!(Looked::default().canonical(missing), missing);
    }
}
