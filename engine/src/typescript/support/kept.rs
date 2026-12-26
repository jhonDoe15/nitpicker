//! What was read from a file, kept while the process lives: the packages of a workspace share most of the files of
//! their programs, and the run's server answers for them one after the other.
use rustc_hash::{FxBuildHasher, FxHashMap};
use std::ffi::{OsStr, OsString};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::SystemTime;

type Stamp = (u64, SystemTime);
type Facts<T> = FxHashMap<OsString, (Stamp, T)>;

/// One fact of type `T` per file, read again when the size or the modification time of the file differs.
pub struct Kept<T>(Mutex<Facts<T>>);

fn stamp_of(file: &OsStr) -> Option<Stamp> {
    let found = std::fs::metadata(file).ok()?;
    Some((found.len(), found.modified().ok()?))
}

impl<T: Clone> Kept<T> {
    pub const fn new() -> Kept<T> {
        Kept(Mutex::new(FxHashMap::with_hasher(FxBuildHasher)))
    }

    fn facts(&self) -> MutexGuard<'_, Facts<T>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The fact of the file, from `read` when it is not known; a `None` from `read` is not kept.
    pub fn of(&self, file: impl AsRef<OsStr>, read: impl FnOnce() -> Option<T>) -> Option<T> {
        let file = file.as_ref();
        let Some(stamp) = stamp_of(file) else {
            return read();
        };
        let known = self.facts().get(file).cloned();
        if let Some((_, fact)) = known.filter(|(then, _)| *then == stamp) {
            return Some(fact);
        }
        let fact = read()?;
        self.facts().insert(file.to_os_string(), (stamp, fact.clone()));
        Some(fact)
    }
}

#[cfg(test)]
mod tests {
    use super::Kept;
    use std::fs::File;
    use std::time::{Duration, SystemTime};

    #[test]
    fn reads_a_file_once_until_its_size_or_its_time_changes() {
        let kept: Kept<String> = Kept::new();
        let file = std::env::temp_dir().join(format!("kept-fact-{}.ts", std::process::id()));
        let read = || std::fs::read_to_string(&file).ok();
        let written = |text: &str, seconds: u64| {
            std::fs::write(&file, text).unwrap();
            let time = SystemTime::UNIX_EPOCH + Duration::from_secs(seconds);
            File::options()
                .write(true)
                .open(&file)
                .unwrap()
                .set_modified(time)
                .unwrap();
        };
        assert_eq!(kept.of(&file, read), None);
        written("one", 1);
        assert_eq!(kept.of(&file, || None), None);
        assert_eq!(kept.of(&file, read).as_deref(), Some("one"));
        assert_eq!(
            kept.of(&file, || unreachable!("the file has not changed")).as_deref(),
            Some("one")
        );
        written("two", 2);
        assert_eq!(kept.of(&file, read).as_deref(), Some("two"));
        written("three", 2);
        assert_eq!(kept.of(&file, read).as_deref(), Some("three"));
        std::fs::remove_file(&file).unwrap();
        assert_eq!(kept.of(&file, read), None);
    }
}
