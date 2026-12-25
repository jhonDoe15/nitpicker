use crate::java::types::index::entries::{canonical, folder_stamp};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::PoisonError;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::SystemTime;

pub type Stamp = (u64, Option<SystemTime>, u64);

#[derive(Clone)]
struct Known {
    target: PathBuf,
    stamp: Stamp,
    seen: (u64, Option<SystemTime>),
}

#[derive(Default)]
pub struct Stamps(Mutex<HashMap<String, Arc<OnceLock<Known>>>>);

impl Stamps {
    fn cells(&self) -> MutexGuard<'_, HashMap<String, Arc<OnceLock<Known>>>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn forget(&self, folder: &str) {
        let target = canonical(Path::new(folder));
        self.cells()
            .retain(|_, cell| cell.get().is_some_and(|known| known.target != target));
    }

    pub fn of(&self, entry: &str) -> (PathBuf, Stamp) {
        let path = Path::new(entry);
        let Ok(now) = std::fs::metadata(path) else {
            return (canonical(path), (0, None, 0));
        };
        let seen = (now.len(), now.modified().ok());
        let read = || {
            let target = canonical(path);
            let stamp = if now.is_dir() {
                folder_stamp(&target)
            } else {
                (seen.0, seen.1, 1)
            };
            Known { target, stamp, seen }
        };
        let cell = self.cells().entry(entry.to_string()).or_default().clone();
        let known = cell.get_or_init(read);
        if known.seen == seen {
            return (known.target.clone(), known.stamp);
        }
        let fresh = read();
        self.cells()
            .insert(entry.to_string(), Arc::new(OnceLock::from(fresh.clone())));
        (fresh.target, fresh.stamp)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> (PathBuf, String) {
        let root = std::env::temp_dir().join(format!("np-stamps-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("a")).expect("folder");
        std::fs::write(root.join("a/B.class"), "one").expect("class");
        let entry = root.to_string_lossy().into_owned();
        (root, entry)
    }

    #[test]
    fn a_folder_is_walked_again_only_once_it_is_forgotten() {
        let (root, entry) = folder("walked");
        let stamps = Stamps::default();
        let first = stamps.of(&entry);
        std::fs::write(root.join("a/B.class"), "longer").expect("class");
        assert_eq!(stamps.of(&entry), first);
        stamps.forget(&format!("{entry}/a/.."));
        assert_eq!(stamps.of(&entry).1.0, 6);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_folder_that_is_replaced_is_walked_again() {
        let (root, entry) = folder("replaced");
        let stamps = Stamps::default();
        assert_eq!(stamps.of(&entry).1.0, 3);
        std::thread::sleep(std::time::Duration::from_millis(50));
        std::fs::remove_dir_all(&root).expect("removed");
        std::fs::create_dir_all(root.join("a")).expect("folder");
        std::fs::write(root.join("a/B.class"), "longer").expect("class");
        assert_eq!(stamps.of(&entry).1.0, 6);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_jar_that_changes_and_an_entry_that_appears_are_read_again() {
        let (root, entry) = folder("jar");
        let stamps = Stamps::default();
        let jar = format!("{entry}/a.jar");
        assert_eq!(stamps.of(&jar).1, (0, None, 0));
        std::fs::write(&jar, "jar").expect("jar");
        assert_eq!(stamps.of(&jar).1.0, 3);
        std::fs::write(&jar, "longer").expect("jar");
        assert_eq!(stamps.of(&jar).1.0, 6);
        let _ = std::fs::remove_dir_all(root);
    }
}
