//! `classes/ClassPath.java`: where a module view finds the class file of a name. Folders in the order given, then
//! the first jar that has the class, then the JDK.
use super::store::{Jar, Store};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub struct ClassPath {
    store: Arc<Store>,
    directories: Vec<PathBuf>,
    archives: Vec<Arc<Jar>>,
}

impl ClassPath {
    pub fn new(store: Arc<Store>, entries: &[String]) -> ClassPath {
        let mut path = ClassPath { store, directories: Vec::new(), archives: Vec::new() };
        for entry in entries {
            let file = Path::new(if entry.is_empty() { "." } else { entry });
            if file.is_dir() {
                path.directories.push(file.to_path_buf());
            } else if file.is_file() && entry.ends_with(".jar") {
                path.archives.extend(path.store.jar(file));
            }
        }
        path
    }

    pub fn store(&self) -> &Store {
        &self.store
    }

    /// `ClassPath.read`: the bytes of the class and a name for the file they come from.
    pub fn read(&self, internal_name: &str) -> Option<(String, Vec<u8>)> {
        let resource = format!("{internal_name}.class");
        for directory in &self.directories {
            let file = directory.join(&resource);
            if file.is_file() {
                return Some((file.to_string_lossy().into_owned(), std::fs::read(&file).ok()?));
            }
        }
        if !resource.starts_with("META-INF/") {
            if let Some(archive) = self.archives.iter().find(|archive| archive.has(&resource)) {
                return Some((format!("{}!{resource}", archive.path.display()), archive.read(&resource)?));
            }
        }
        self.store.jdk_class(internal_name)
    }
}
