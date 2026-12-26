//! `classes/ClassPath.java`: where a module view finds the class file of a name. Folders in the order given, then
//! the first jar that has the class, then the JDK. A class none of them has is looked for on the class paths of
//! the modules the view depends on (`behind`): a module compiled against a library does not hand that library
//! to the modules that use it, but its classes still extend and call the library's.
pub mod found;

use super::store::{Entry, Jar, Store};
use found::Found;
use rustc_hash::FxHashSet;
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

type Listed = Vec<(PathBuf, Arc<FxHashSet<String>>)>;

pub struct ClassPath {
    store: Arc<Store>,
    directories: Vec<PathBuf>,
    archives: Vec<Arc<Jar>>,
    behind_directories: Vec<PathBuf>,
    behind_listed: OnceLock<Listed>,
    behind_archives: Vec<Arc<Jar>>,
}

impl ClassPath {
    /// `behind` are the entries of the class paths of the modules behind this one, nearest first.
    pub fn new(store: Arc<Store>, entries: &[&str], behind: &[&str]) -> ClassPath {
        let split = |entries: &[&str]| {
            let (mut directories, mut archives) = (Vec::new(), Vec::new());
            for entry in entries {
                match store.entry(entry) {
                    Entry::Folder(folder) => directories.push(folder),
                    Entry::Archive(jar) => archives.push(jar),
                    Entry::Neither => {}
                }
            }
            (directories, archives)
        };
        let ((directories, archives), (behind_directories, behind_archives)) = (split(entries), split(behind));
        let behind_listed = OnceLock::new();
        ClassPath {
            store,
            directories,
            archives,
            behind_directories,
            behind_listed,
            behind_archives,
        }
    }

    pub fn store(&self) -> &Store {
        &self.store
    }

    /// The manifest of the jar the class is read from; `None` for a class of a folder or of the JDK.
    pub fn manifest(&self, internal_name: &str) -> Option<String> {
        let resource = format!("{internal_name}.class");
        if self
            .directories
            .iter()
            .any(|directory| directory.join(&resource).is_file())
        {
            return None;
        }
        let jar = self
            .archives
            .iter()
            .chain(&self.behind_archives)
            .find(|archive| archive.has(&resource))?;
        String::from_utf8(jar.read("META-INF/MANIFEST.MF")?).ok()
    }

    /// `ClassPath.read`, up to the bytes: where the class file of the name is.
    pub fn find(&self, internal_name: &str) -> Option<Found> {
        let resource = format!("{internal_name}.class");
        let mut files = self.directories.iter().map(|directory| directory.join(&resource));
        if let Some(file) = files.find(|file| file.is_file()) {
            return Some(Found::File(file));
        }
        let in_archive = |archives: &[Arc<Jar>]| {
            let archive = archives.iter().find(|archive| archive.has(&resource))?;
            Some(Found::Packed(archive.clone(), resource.clone()))
        };
        let packed = !resource.starts_with("META-INF/");
        if let Some(found) = in_archive(&self.archives).filter(|_| packed) {
            return Some(found);
        }
        if let Some(found) = self.store.jdk_class(internal_name) {
            return Some(found);
        }
        let listed = self.behind_listed.get_or_init(|| {
            let list = |folder: &PathBuf| (folder.clone(), self.store.files_in(folder));
            self.behind_directories.iter().map(list).collect()
        });
        if let Some((directory, _)) = listed.iter().find(|(_, files)| files.contains(&resource)) {
            return Some(Found::File(directory.join(&resource)));
        }
        in_archive(&self.behind_archives).filter(|_| packed)
    }
}
