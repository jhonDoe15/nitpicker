//! The class path entries a process has listed. A process that answers one Java request lists each entry for it and
//! drops the listing with the request's index. A process that answers several (`java-requests`) keeps each listing,
//! keyed by the entry's canonical path, size and modification time, and so lists, reads, parses and scans each class
//! file of an entry once for all its requests. Each request still builds its own index over the listings, in the order
//! of its own class path, so two requests whose class paths hold a class in a different order each find their own.
use super::super::model::ClassInfo;
use super::super::super_wildcards::Placed;
use super::{Archived, Origin};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::SystemTime;

/// A class file of an entry, with what was learned from its bytes. Shared by every request whose class path names
/// the entry: the class file's bytes do not depend on the request.
pub(super) struct Stored {
    pub(super) origin: Origin,
    pub(super) parsed: OnceLock<Option<ClassInfo>>,
    /// Whether the bytes mention a marking annotation and `GuardedBy`; see `class_scan`.
    pub(super) mentions: OnceLock<(bool, bool)>,
    /// The `? super` sites of the class file; see `super_wildcards::class_file_placed`.
    pub(super) placed: OnceLock<Vec<Option<Placed>>>,
}

impl Stored {
    pub(super) fn new(origin: Origin) -> Arc<Stored> {
        Arc::new(Stored { origin, parsed: OnceLock::new(), mentions: OnceLock::new(), placed: OnceLock::new() })
    }
}

/// How an entry is listed: a folder of class files, a jar or jmod, a JDK's `lib/modules`, or `ct.sym` for a release.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Kind {
    Folder,
    Archive,
    Image,
    Release(u32),
}

#[derive(Clone, PartialEq, Eq, Hash)]
struct Key {
    path: PathBuf,
    kind: Kind,
    size: u64,
    modified: Option<SystemTime>,
}

struct Kept {
    listed: Arc<Archived>,
    /// The JDK's entries, which every request names: kept until the process ends.
    jdk: bool,
}

#[derive(Default)]
struct Store {
    kept: HashMap<Key, Kept>,
    listed: usize,
    reused: usize,
    dropped: usize,
}

static STORE: OnceLock<Mutex<Store>> = OnceLock::new();

/// Keeps the listings of this process's entries from now on.
pub fn keep() {
    let _ = STORE.set(Mutex::new(Store::default()));
}

fn key(path: &Path, kind: Kind) -> Key {
    let path = canonical(path);
    let metadata = std::fs::metadata(&path).ok();
    Key { size: metadata.as_ref().map_or(0, std::fs::Metadata::len), modified: metadata.and_then(|found| found.modified().ok()), path, kind }
}

/// The path an entry is kept under: canonical where it exists, else as given.
pub fn canonical(path: &Path) -> PathBuf {
    path.canonicalize().unwrap_or_else(|_| path.to_path_buf())
}

/// The listing of an entry: the kept one, else `list`'s, kept when the store is on.
pub(super) fn listed(path: &Path, kind: Kind, jdk: bool, list: impl FnOnce() -> Archived) -> Arc<Archived> {
    let Some(store) = STORE.get() else { return Arc::new(list()) };
    let key = key(path, kind);
    let lock = || store.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    {
        let mut kept = lock();
        if let Some(found) = kept.kept.get(&key).map(|found| found.listed.clone()) {
            kept.reused += 1;
            return found;
        }
    }
    let listed = Arc::new(list());
    let mut kept = lock();
    kept.listed += 1;
    kept.kept.entry(key).or_insert(Kept { listed, jdk }).listed.clone()
}

/// Drops the kept entries outside the JDK whose canonical path is not among `named`.
pub fn retain(named: &HashSet<PathBuf>) {
    let Some(store) = STORE.get() else { return };
    let mut store = store.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let before = store.kept.len();
    store.kept.retain(|key, kept| kept.jdk || named.contains(&key.path));
    store.dropped += before - store.kept.len();
}

/// The store's totals: entries listed, listings reused, entries dropped, entries kept now.
pub fn totals() -> (usize, usize, usize, usize) {
    let Some(store) = STORE.get() else { return (0, 0, 0, 0) };
    let store = store.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    (store.listed, store.reused, store.dropped, store.kept.len())
}
