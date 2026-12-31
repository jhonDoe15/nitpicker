//! A jar or `jmod` that stays readable without its parsed directory: each entry keeps only its name and where its
//! bytes are, and whoever opens the same unchanged file shares the one listing.
#[cfg(test)]
mod tests;

use rustc_hash::FxHashMap;
use std::collections::HashMap;
use std::fs::{File, Metadata};
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex, PoisonError, Weak};
use std::time::SystemTime;
use zip::CompressionMethod;

const LOCAL_HEADER: [u8; 4] = [b'P', b'K', 3, 4];

struct Entry {
    name: Arc<str>,
    header: u64,
    packed: u64,
    size: u64,
    crc: u32,
    method: Option<CompressionMethod>,
}

pub struct Jar {
    pub path: PathBuf,
    file: Mutex<File>,
    entries: Vec<Entry>,
    by_name: FxHashMap<Arc<str>, u32>,
}

/// What tells one state of a file from another: its canonical path, size, modification time and, on Unix, its
/// inode and change time.
type Stamp = (PathBuf, u64, Option<SystemTime>, (u64, i64, i64));

#[cfg(unix)]
fn identity(metadata: &Metadata) -> (u64, i64, i64) {
    use std::os::unix::fs::MetadataExt;
    (metadata.ino(), metadata.ctime(), metadata.ctime_nsec())
}

#[cfg(not(unix))]
fn identity(_: &Metadata) -> (u64, i64, i64) {
    (0, 0, 0)
}

static OPEN: LazyLock<Mutex<HashMap<Stamp, Weak<Jar>>>> = LazyLock::new(Mutex::default);

impl Jar {
    pub fn open(path: &Path) -> Option<Arc<Jar>> {
        let file = File::open(path).ok()?;
        let metadata = file.metadata().ok()?;
        let canonical = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
        let stamp = (canonical, metadata.len(), metadata.modified().ok(), identity(&metadata));
        let open = || OPEN.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(jar) = open().get(&stamp).and_then(Weak::upgrade) {
            return Some(jar);
        }
        let jar = Arc::new(Jar::list(path, file)?);
        let mut open = open();
        open.retain(|_, kept| kept.strong_count() > 0);
        if let Some(first) = open.get(&stamp).and_then(Weak::upgrade) {
            return Some(first);
        }
        open.insert(stamp, Arc::downgrade(&jar));
        Some(jar)
    }

    fn list(path: &Path, file: File) -> Option<Jar> {
        let archive = zip::ZipArchive::new(BufReader::new(file)).ok()?;
        let entry = |at| {
            let name = archive.name_for_index(at).and_then(Result::ok);
            let name: Arc<str> = name.as_deref().unwrap_or_default().into();
            let found = archive.by_index_data(at).ok();
            let readable = found.as_ref().filter(|found| !found.encrypted());
            Entry {
                name,
                header: readable.map_or(0, |found| found.header_start()),
                packed: readable.map_or(0, |found| found.compressed_size()),
                size: readable.map_or(0, |found| found.size()),
                crc: readable.map_or(0, |found| found.crc32()),
                method: readable.map(|found| found.compression()),
            }
        };
        let entries: Vec<Entry> = (0..archive.len()).map(entry).collect();
        let places = entries.iter().enumerate();
        let by_name = places.map(|(at, entry)| (entry.name.clone(), at as u32)).collect();
        Some(Jar {
            path: path.to_path_buf(),
            file: Mutex::new(archive.into_inner().into_inner()),
            entries,
            by_name,
        })
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// The name of the entry at a position of the directory; empty when it cannot be decoded.
    pub fn name(&self, at: usize) -> &str {
        self.entries.get(at).map_or("", |entry| &entry.name)
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.entries.iter().map(|entry| &*entry.name)
    }

    pub fn position(&self, name: &str) -> Option<usize> {
        self.by_name.get(name).map(|at| *at as usize)
    }

    pub fn has(&self, name: &str) -> bool {
        self.by_name.contains_key(name)
    }

    /// The size of an entry when it is unpacked.
    pub fn size(&self, name: &str) -> Option<u64> {
        let entry = &self.entries[self.position(name)?];
        entry.method.map(|_| entry.size)
    }

    pub fn read(&self, name: &str) -> Option<Vec<u8>> {
        self.read_at(self.position(name)?)
    }

    /// The unpacked bytes of the entry at a position, `None` when it is encrypted, packed in a way the engine does
    /// not unpack, or damaged.
    pub fn read_at(&self, at: usize) -> Option<Vec<u8>> {
        let entry = self.entries.get(at)?;
        let method = entry.method?;
        let packed = self.packed(entry)?;
        let bytes = match method {
            CompressionMethod::Stored => packed,
            CompressionMethod::Deflated => {
                let mut bytes = Vec::with_capacity(entry.size.min(1 << 24) as usize);
                flate2::read::DeflateDecoder::new(packed.as_slice())
                    .take(entry.size.saturating_add(1))
                    .read_to_end(&mut bytes)
                    .ok()?;
                bytes
            }
            _ => return None,
        };
        (bytes.len() as u64 <= entry.size && crc32fast::hash(&bytes) == entry.crc).then_some(bytes)
    }

    fn packed(&self, entry: &Entry) -> Option<Vec<u8>> {
        let mut file = self.file.lock().unwrap_or_else(PoisonError::into_inner);
        file.seek(SeekFrom::Start(entry.header)).ok()?;
        let mut header = [0; 30];
        file.read_exact(&mut header).ok()?;
        if header[..4] != LOCAL_HEADER {
            return None;
        }
        let length = |at: usize| i64::from(u16::from_le_bytes([header[at], header[at + 1]]));
        file.seek(SeekFrom::Current(length(26) + length(28))).ok()?;
        let mut packed = Vec::new();
        (&mut *file).take(entry.packed).read_to_end(&mut packed).ok()?;
        (packed.len() as u64 == entry.packed).then_some(packed)
    }
}
