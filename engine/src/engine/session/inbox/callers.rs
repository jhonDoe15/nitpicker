use std::fs::File;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const CALLER: &str = ".caller";
const CHECK_EVERY: Duration = Duration::from_millis(250);

fn file_of(folder: &Path, id: &str) -> PathBuf {
    folder.join(format!("{id}{CALLER}"))
}

pub struct Caller {
    path: PathBuf,
    locked: Option<File>,
}

impl Caller {
    pub fn announce(folder: &Path, id: &str) -> Caller {
        let path = file_of(folder, id);
        let locked = File::create(&path).ok().filter(|file| file.lock().is_ok());
        if locked.is_none() {
            let _ = std::fs::remove_file(&path);
        }
        Caller { path, locked }
    }

    pub fn served(self) {
        drop(self.locked);
        let _ = std::fs::remove_file(self.path);
    }
}

pub fn gone(folder: &Path, id: &str) -> bool {
    let path = file_of(folder, id);
    let gone = File::open(&path).is_ok_and(|file| file.try_lock().is_ok()) && path.exists();
    if gone {
        let _ = std::fs::remove_file(path);
    }
    gone
}

pub struct Checks(Instant);

impl Checks {
    pub fn new() -> Checks {
        Checks(Instant::now())
    }

    pub fn due(&mut self) -> bool {
        let due = self.0.elapsed() >= CHECK_EVERY;
        if due {
            self.0 = Instant::now();
        }
        due
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_caller_is_gone_once_its_lock_is_released_without_an_answer() {
        let folder = std::env::temp_dir().join(format!("nitpicker-callers-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("folder");
        assert!(!gone(&folder, "unannounced"));
        let waiting = Caller::announce(&folder, "one");
        assert!(!gone(&folder, "one"));
        drop(waiting);
        assert!(gone(&folder, "one") && !file_of(&folder, "one").exists());
        Caller::announce(&folder, "two").served();
        assert!(!gone(&folder, "two"));
        std::fs::remove_dir_all(folder).expect("cleanup");
    }
}
