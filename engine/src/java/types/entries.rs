//! The class path entries a process has listed. A process that answers one Java request lists each entry for it and
//! drops the listing with the request's index. A process that answers several (`java-requests`) keeps each listing,
//! keyed by the entry's canonical path, size and modification time, and so lists, reads, parses and scans each class
//! file of an entry once for all its requests. Each request still builds its own index over the listings, in the order
//! of its own class path, so two requests whose class paths hold a class in a different order each find their own.
//! A build session (`engine::session`) keeps the listings between its units and drops the ones used longest ago,
//! outside the JDK and not named by a unit running or waiting, when its memory budget runs short (`evict`).
use super::super::model::ClassInfo;
use super::super::super_wildcards::Placed;
use super::{Archived, Origin};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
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
    /// The size of the class file once it was parsed, for the bytes the store holds.
    read: AtomicUsize,
}

/// The class files the process has parsed, and their bytes.
static PARSED: (AtomicU64, AtomicU64) = (AtomicU64::new(0), AtomicU64::new(0));

impl Stored {
    pub(super) fn new(origin: Origin) -> Arc<Stored> {
        Arc::new(Stored { origin, parsed: OnceLock::new(), mentions: OnceLock::new(), placed: OnceLock::new(), read: AtomicUsize::new(0) })
    }

    /// The class parsed from the bytes `bytes` gives, the first time it is asked for.
    pub(super) fn parse(&self, bytes: impl FnOnce() -> Option<Vec<u8>>) -> Option<&ClassInfo> {
        let parse = || {
            let bytes = bytes()?;
            self.read.store(bytes.len(), Ordering::Relaxed);
            PARSED.0.fetch_add(1, Ordering::Relaxed);
            PARSED.1.fetch_add(bytes.len() as u64, Ordering::Relaxed);
            super::classfile::parse(&bytes)
        };
        self.parsed.get_or_init(parse).as_ref()
    }

    /// About what the class takes in memory: its name and slot, and its decoded class once parsed.
    fn held(&self, name: &str) -> u64 {
        (name.len() + SLOT) as u64 + DECODED * self.read.load(Ordering::Relaxed) as u64
    }
}

/// About what a listed class takes before it is parsed, in bytes.
const SLOT: usize = 160;
/// About how many times its class file a decoded class takes.
const DECODED: u64 = 4;

/// The class files the process has parsed and their bytes, so far.
pub fn parsed() -> (u64, u64) {
    (PARSED.0.load(Ordering::Relaxed), PARSED.1.load(Ordering::Relaxed))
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
    /// For a folder, the files under it: a class rebuilt in place changes neither the folder's size nor its time.
    files: u64,
}

struct Kept {
    listed: Arc<Archived>,
    /// The JDK's entries, which every request names: kept until the process ends.
    jdk: bool,
    /// When the entry was last listed or reused, by `Store::clock`.
    used: u64,
}

#[derive(Default)]
struct Store {
    kept: HashMap<Key, Kept>,
    clock: u64,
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
    if kind == Kind::Folder {
        let (size, modified, files) = folder_stamp(&path);
        return Key { path, kind, size, modified, files };
    }
    let metadata = std::fs::metadata(&path).ok();
    let (size, modified) = (metadata.as_ref().map_or(0, std::fs::Metadata::len), metadata.and_then(|found| found.modified().ok()));
    Key { size, modified, path, kind, files: 0 }
}

/// The bytes, the latest time and the count of the files under a folder, folders' own times included.
pub fn folder_stamp(folder: &Path) -> (u64, Option<SystemTime>, u64) {
    let (mut size, mut modified, mut files) = (0, None, 0);
    let mut pending = vec![folder.to_path_buf()];
    while let Some(folder) = pending.pop() {
        modified = modified.max(std::fs::metadata(&folder).and_then(|found| found.modified()).ok());
        for entry in std::fs::read_dir(&folder).into_iter().flatten().flatten() {
            let Ok(metadata) = entry.metadata() else { continue };
            if metadata.is_dir() {
                pending.push(entry.path());
            } else {
                (size, files) = (size + metadata.len(), files + 1);
                modified = modified.max(metadata.modified().ok());
            }
        }
    }
    (size, modified, files)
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
        kept.clock += 1;
        let clock = kept.clock;
        if let Some(found) = kept.kept.get_mut(&key) {
            found.used = clock;
            let found = found.listed.clone();
            kept.reused += 1;
            return found;
        }
    }
    let listed = Arc::new(list());
    let mut kept = lock();
    kept.listed += 1;
    kept.clock += 1;
    let used = kept.clock;
    kept.kept.entry(key).or_insert(Kept { listed, jdk, used }).listed.clone()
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

fn held(listed: &Archived) -> u64 {
    listed.classes.iter().map(|(name, stored)| stored.held(name)).sum::<u64>() + listed.versioned.iter().map(|stored| stored.held("")).sum::<u64>()
}

/// About how many bytes the kept entries hold, the JDK's included.
pub fn bytes_held() -> u64 {
    let Some(store) = STORE.get() else { return 0 };
    let store = store.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    store.kept.values().map(|kept| held(&kept.listed)).sum()
}

/// Drops kept entries outside the JDK whose canonical path is not among `named`, used longest ago first, until about
/// `free` bytes are dropped; `u64::MAX` drops every such entry. Returns the entries and the bytes dropped. A unit that
/// still holds a dropped listing keeps it until it ends.
pub fn evict(named: &HashSet<PathBuf>, free: u64) -> (usize, u64) {
    let Some(store) = STORE.get() else { return (0, 0) };
    let mut store = store.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut candidates: Vec<(u64, Key, u64)> = store
        .kept
        .iter()
        .filter(|(key, kept)| !kept.jdk && !named.contains(&key.path))
        .map(|(key, kept)| (kept.used, key.clone(), held(&kept.listed)))
        .collect();
    candidates.sort_by_key(|(used, ..)| *used);
    let (mut dropped, mut freed) = (0, 0);
    for (_, key, bytes) in candidates {
        if freed >= free {
            break;
        }
        store.kept.remove(&key);
        (dropped, freed) = (dropped + 1, freed + bytes);
    }
    store.dropped += dropped;
    (dropped, freed)
}
