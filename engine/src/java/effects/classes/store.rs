//! What every module view of one engine run shares: each class file is decoded once, and its lines and frames are
//! worked out once, however many modules have it on their class path or among their in-build dependencies.
pub use super::loaded::Loaded;
use super::path::found::Found;
use crate::java::bytecode::class::{ClassFile, Options};
use crate::java::types::jimage;
use rustc_hash::{FxHashMap, FxHashSet};
use std::borrow::Cow;
use std::hash::Hash;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

type Archive = zip::ZipArchive<std::io::BufReader<std::fs::File>>;

/// An open jar or `jmod` and its entry names in the order of its directory.
pub struct Jar {
    pub path: PathBuf,
    archive: Mutex<Archive>,
    pub names: Vec<String>,
    by_name: FxHashMap<String, usize>,
}

impl Jar {
    fn open(path: &Path) -> Option<Jar> {
        let file = std::fs::File::open(path).ok()?;
        let archive = zip::ZipArchive::new(std::io::BufReader::new(file)).ok()?;
        let name = |at| {
            archive
                .name_for_index(at)
                .and_then(Result::ok)
                .map_or_default(Cow::into_owned)
        };
        let names: Vec<String> = (0..archive.len()).map(name).collect();
        let by_name = names.iter().enumerate().map(|(at, name)| (name.clone(), at)).collect();
        Some(Jar {
            path: path.to_path_buf(),
            archive: Mutex::new(archive),
            names,
            by_name,
        })
    }

    pub fn has(&self, name: &str) -> bool {
        self.by_name.contains_key(name)
    }

    /// The size of an entry when it is unpacked.
    pub fn size(&self, name: &str) -> Option<u64> {
        let mut archive = self.archive.lock().ok()?;
        Some(archive.by_index(*self.by_name.get(name)?).ok()?.size())
    }

    pub fn read(&self, name: &str) -> Option<Vec<u8>> {
        let mut archive = self.archive.lock().ok()?;
        let mut entry = archive.by_index(*self.by_name.get(name)?).ok()?;
        let mut bytes = Vec::with_capacity(entry.size() as usize);
        entry.read_to_end(&mut bytes).ok()?;
        Some(bytes)
    }
}

/// The classes of the JDK the engine was pointed at, which stand in for "the classes of the running JVM".
enum Jdk {
    Modules(Vec<Arc<Jar>>),
    Image(Arc<jimage::Opened>, FxHashMap<String, usize>),
}

/// What a class path entry is: a folder, a jar that can be opened, or nothing a class can come from.
#[derive(Clone)]
pub enum Entry {
    Folder(PathBuf),
    Archive(Arc<Jar>),
    Neither,
}

type Cells<K, V> = Mutex<FxHashMap<K, Arc<OnceLock<V>>>>;

fn cell<K: Hash + Eq, V>(cells: &Cells<K, V>, key: K) -> Arc<OnceLock<V>> {
    cells
        .lock()
        .expect("no thread panics while it holds the map")
        .entry(key)
        .or_default()
        .clone()
}

type Classes = Cells<String, Option<Arc<Loaded>>>;

pub struct Opened {
    classes: Arc<Classes>,
    again: bool,
}

pub fn entry_key(entry: &str) -> String {
    Path::new(entry)
        .components()
        .collect::<PathBuf>()
        .to_string_lossy()
        .into_owned()
}

#[derive(Default)]
pub struct Store {
    jars: Cells<PathBuf, Option<Arc<Jar>>>,
    entries: Cells<String, Entry>,
    folders: Cells<PathBuf, Arc<FxHashSet<String>>>,
    loaded: Mutex<FxHashMap<String, Arc<Classes>>>,
    forgotten: Mutex<FxHashSet<String>>,
    decoded_again: AtomicUsize,
    reads: AtomicUsize,
    headers: Cells<String, Option<Arc<ClassFile>>>,
    jdk: OnceLock<Jdk>,
}

const HEADER: Options = Options {
    skip_code: true,
    skip_debug: true,
    skip_frames: true,
};

impl Store {
    pub fn jar(&self, path: &Path) -> Option<Arc<Jar>> {
        cell(&self.jars, path.to_path_buf())
            .get_or_init(|| Jar::open(path).map(Arc::new))
            .clone()
    }

    /// What the entry of a class path is, asked of the file system once per run.
    pub fn entry(&self, entry: &str) -> Entry {
        let kind = || {
            let file = Path::new(if entry.is_empty() { "." } else { entry });
            if file.is_dir() {
                Entry::Folder(file.to_path_buf())
            } else if file.is_file() && entry.ends_with(".jar") {
                self.jar(file).map_or(Entry::Neither, Entry::Archive)
            } else {
                Entry::Neither
            }
        };
        cell(&self.entries, entry.to_string()).get_or_init(kind).clone()
    }

    /// The class files under a folder, as the resource names a class path asks for (`a/B.class`).
    pub fn files_in(&self, folder: &Path) -> Arc<FxHashSet<String>> {
        let list = || {
            let walked = walkdir::WalkDir::new(folder)
                .follow_links(true)
                .into_iter()
                .filter_map(Result::ok);
            let class = |entry: &walkdir::DirEntry| entry.path().extension().is_some_and(|kind| kind == "class");
            let files = walked.filter(|entry| entry.file_type().is_file() && class(entry));
            let name = |entry: walkdir::DirEntry| {
                let inside = entry.path().strip_prefix(folder).ok()?;
                let parts: Vec<_> = inside
                    .components()
                    .map(|part| part.as_os_str().to_string_lossy())
                    .collect();
                Some(parts.join("/"))
            };
            Arc::new(files.filter_map(name).collect())
        };
        cell(&self.folders, folder.to_path_buf()).get_or_init(list).clone()
    }

    pub fn opened(&self, entry: &str) -> Opened {
        let key = entry_key(entry);
        let again = self
            .forgotten
            .lock()
            .expect("no thread panics while it holds the set")
            .contains(&key);
        Opened {
            classes: self.classes().entry(key).or_default().clone(),
            again,
        }
    }

    /// The class of a class file of an entry with its code, read once per `origin`; `None` when ASM cannot read it.
    pub fn loaded(&self, entry: &Opened, origin: &str, bytes: impl FnOnce() -> Option<Vec<u8>>) -> Option<Arc<Loaded>> {
        let read = || {
            self.reads.fetch_add(1, Ordering::Relaxed);
            if entry.again {
                self.decoded_again.fetch_add(1, Ordering::Relaxed);
            }
            ClassFile::read(&bytes()?, Options::default())
                .ok()
                .map(|class| Arc::new(Loaded::new(class)))
        };
        cell(&entry.classes, origin.to_string()).get_or_init(read).clone()
    }

    fn classes(&self) -> MutexGuard<'_, FxHashMap<String, Arc<Classes>>> {
        self.loaded.lock().expect("no thread panics while it holds the map")
    }

    pub fn forget(&self, entry: &str) -> usize {
        let Some(classes) = self.classes().remove(entry) else {
            return 0;
        };
        self.forgotten
            .lock()
            .expect("no thread panics while it holds the set")
            .insert(entry.to_string());
        classes.lock().expect("no thread panics while it holds the map").len()
    }

    pub fn decoded(&self) -> usize {
        let count = |classes: &Arc<Classes>| classes.lock().expect("no thread panics while it holds the map").len();
        self.classes().values().map(count).sum()
    }

    pub fn reads(&self) -> usize {
        self.reads.load(Ordering::Relaxed)
    }

    pub fn decoded_again(&self) -> usize {
        self.decoded_again.load(Ordering::Relaxed)
    }

    /// The class of a library class file without its code, as `ClassIndex` reads headers and libraries. Its bytes
    /// are read once per origin, whatever number of modules ask for the class; the outer `None` is a class file whose
    /// bytes cannot be read, which is tried again on the next ask, the inner one a class ASM cannot read.
    pub fn header(&self, found: &Found) -> Option<Option<Arc<ClassFile>>> {
        let kept = cell(&self.headers, found.origin());
        if let Some(known) = kept.get() {
            return Some(known.clone());
        }
        let bytes = found.bytes()?;
        let class = || ClassFile::read(&bytes, HEADER).ok().map(Arc::new);
        Some(kept.get_or_init(class).clone())
    }

    fn jdk(&self) -> &Jdk {
        self.jdk.get_or_init(|| {
            let entries = crate::java::types::project::jdk_modules();
            let image = entries
                .first()
                .filter(|entry| entries.len() == 1 && entry.extension().is_none());
            if let Some(opened) = image.and_then(|path| jimage::classes(path)) {
                let names = opened
                    .entries
                    .iter()
                    .enumerate()
                    .map(|(at, entry)| (entry.name.clone(), at))
                    .collect();
                return Jdk::Image(opened, names);
            }
            Jdk::Modules(entries.iter().filter_map(|entry| self.jar(entry)).collect())
        })
    }

    /// Where the class file of a JDK class is.
    pub fn jdk_class(&self, name: &str) -> Option<Found> {
        match self.jdk() {
            Jdk::Modules(modules) => {
                let entry = format!("classes/{name}.class");
                let module = modules.iter().find(|module| module.has(&entry))?;
                Some(Found::Module(module.clone(), name.to_string()))
            }
            Jdk::Image(opened, names) => Some(Found::Image(opened.clone(), *names.get(name)?)),
        }
    }
}
