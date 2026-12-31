//! The bytes of the files a session's units read, each read once: a kept file is used again while its size and
//! modification time are unchanged. A process that never calls `keep` reads every file as before.
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::SystemTime;

#[cfg(test)]
mod tests;

/// The bytes kept at most.
const LIMIT: u64 = 256 << 20;

struct Kept {
    bytes: Arc<Vec<u8>>,
    modified: SystemTime,
    used: u64,
}

pub struct Store {
    limit: u64,
    kept: HashMap<PathBuf, Kept>,
    held: u64,
    clock: u64,
    reads: u64,
    reused: u64,
}

static STORE: OnceLock<Mutex<Store>> = OnceLock::new();

fn locked(store: &Mutex<Store>) -> MutexGuard<'_, Store> {
    store.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Keeps what `read` reads from now on.
pub fn keep() {
    STORE.get_or_init(|| Mutex::new(Store::new(LIMIT)));
}

/// The bytes of the file.
pub fn read(path: &Path) -> std::io::Result<Arc<Vec<u8>>> {
    match STORE.get() {
        Some(store) => read_in(store, path),
        None => std::fs::read(path).map(Arc::new),
    }
}

fn read_in(store: &Mutex<Store>, path: &Path) -> std::io::Result<Arc<Vec<u8>>> {
    let metadata = std::fs::metadata(path)?;
    let modified = metadata.modified()?;
    if let Some(bytes) = locked(store).reuse(path, metadata.len(), modified) {
        return Ok(bytes);
    }
    let bytes = Arc::new(std::fs::read(path)?);
    locked(store).add(path, bytes.clone(), modified);
    Ok(bytes)
}

/// Drops the files used longest ago until about `free` bytes are dropped: the count and the bytes dropped.
pub fn evict(free: u64) -> (usize, u64) {
    STORE.get().map_or((0, 0), |store| locked(store).drop_oldest(free))
}

/// Files read, files used again and bytes held.
pub fn totals() -> (u64, u64, u64) {
    STORE.get().map_or((0, 0, 0), |store| {
        let store = locked(store);
        (store.reads, store.reused, store.held)
    })
}

impl Store {
    fn new(limit: u64) -> Store {
        Store {
            limit,
            kept: HashMap::new(),
            held: 0,
            clock: 0,
            reads: 0,
            reused: 0,
        }
    }

    fn reuse(&mut self, path: &Path, length: u64, modified: SystemTime) -> Option<Arc<Vec<u8>>> {
        self.clock += 1;
        let kept = self.kept.get_mut(path)?;
        if kept.bytes.len() as u64 != length || kept.modified != modified {
            return None;
        }
        kept.used = self.clock;
        self.reused += 1;
        Some(kept.bytes.clone())
    }

    fn add(&mut self, path: &Path, bytes: Arc<Vec<u8>>, modified: SystemTime) {
        self.reads += 1;
        self.held += bytes.len() as u64;
        let used = self.clock;
        let kept = Kept { bytes, modified, used };
        if let Some(earlier) = self.kept.insert(path.to_path_buf(), kept) {
            self.held -= earlier.bytes.len() as u64;
        }
        if self.held > self.limit {
            self.drop_oldest(self.held - self.limit / 4 * 3);
        }
    }

    fn drop_oldest(&mut self, free: u64) -> (usize, u64) {
        let mut oldest: Vec<(u64, PathBuf)> = self.kept.iter().map(|(path, kept)| (kept.used, path.clone())).collect();
        oldest.sort();
        let (mut count, mut freed) = (0, 0);
        for (_, path) in oldest {
            if freed >= free {
                break;
            }
            if let Some(kept) = self.kept.remove(&path) {
                count += 1;
                freed += kept.bytes.len() as u64;
            }
        }
        self.held -= freed;
        (count, freed)
    }
}
