use super::lock;
use std::fs::{self, File, FileTimes, OpenOptions};
use std::path::Path;
use std::time::{Duration, SystemTime};

const DAY: Duration = Duration::from_secs(24 * 60 * 60);
const UNUSED_AFTER_DAYS: u32 = 14;
const SOURCE_FILE: &str = "source-folder";
const RETIRED_SUFFIX: &str = ".unused";
const LOCK_TIMEOUT: Duration = Duration::from_secs(5);
const REMOVAL_ATTEMPTS: usize = 10;
const REMOVAL_WAIT: Duration = Duration::from_millis(100);

pub fn make_private(folder: &Path) -> std::io::Result<()> {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(folder)
}

#[cfg(unix)]
fn set_mode(path: &Path, mode: u32) {
    let _ = fs::set_permissions(path, std::os::unix::fs::PermissionsExt::from_mode(mode));
}

#[cfg(not(unix))]
fn set_mode(path: &Path, _mode: u32) {
    if let Ok(found) = fs::metadata(path) {
        let mut permissions = found.permissions();
        permissions.set_readonly(false);
        let _ = fs::set_permissions(path, permissions);
    }
}

pub fn unlock_tree(folder: &Path) {
    let mut pending = vec![folder.to_path_buf()];
    while let Some(current) = pending.pop() {
        let Ok(found) = fs::symlink_metadata(&current) else {
            continue;
        };
        if found.is_symlink() {
            continue;
        }
        if !found.is_dir() {
            set_mode(&current, 0o600);
            continue;
        }
        set_mode(&current, 0o700);
        let entries = fs::read_dir(&current).into_iter().flatten().flatten();
        let plain = entries.filter(|entry| entry.file_type().is_ok_and(|kind| !kind.is_symlink()));
        pending.extend(plain.map(|entry| entry.path()));
    }
}

pub fn remove_tree(target: &Path) -> std::io::Result<()> {
    let mut attempt = 1;
    loop {
        let removed = match fs::symlink_metadata(target) {
            Ok(found) if found.is_dir() => fs::remove_dir_all(target),
            Ok(_) => fs::remove_file(target).or_else(|problem| fs::remove_dir(target).map_err(|_| problem)),
            Err(_) => Ok(()),
        };
        match removed {
            Err(_) if attempt < REMOVAL_ATTEMPTS => std::thread::sleep(REMOVAL_WAIT),
            done => return done,
        }
        attempt += 1;
    }
}

fn open_folder(folder: &Path) -> std::io::Result<File> {
    let mut options = OpenOptions::new();
    #[cfg(unix)]
    options.read(true);
    #[cfg(windows)]
    std::os::windows::fs::OpenOptionsExt::custom_flags(options.write(true), 0x0200_0000);
    options.open(folder)
}

fn touch(folder: &Path, source: &str) -> std::io::Result<()> {
    make_private(folder)?;
    fs::write(folder.join(SOURCE_FILE), source)?;
    let now = SystemTime::now();
    open_folder(folder)?.set_times(FileTimes::new().set_accessed(now).set_modified(now))
}

fn source_of(folder: &Path) -> Option<String> {
    fs::read_to_string(folder.join(SOURCE_FILE)).ok()
}

pub fn is_project_folder(name: &str) -> bool {
    name.len() == 16 && name.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

fn is_unused(folder: &Path, is_active: &dyn Fn(&Path) -> bool) -> bool {
    let modified = fs::metadata(folder).and_then(|found| found.modified());
    let Ok(unused_for) = modified.map(|then| then.elapsed().unwrap_or_default()) else {
        return false;
    };
    if unused_for <= DAY {
        return false;
    }
    let is_gone = source_of(folder).is_some_and(|source| !Path::new(&source).exists());
    (is_gone || unused_for > DAY * UNUSED_AFTER_DAYS) && !is_active(folder)
}

fn each_folder(root: &Path, wanted: impl Fn(&str) -> bool, mut operation: impl FnMut(&Path)) {
    let entries = fs::read_dir(root).into_iter().flatten().flatten();
    let found: Vec<_> = entries
        .filter(|entry| wanted(&entry.file_name().to_string_lossy()))
        .map(|entry| entry.path())
        .collect();
    for folder in found {
        operation(&folder);
    }
}

pub fn use_folder(folder: &Path, source: &str, is_active: &dyn Fn(&Path) -> bool, after_retire: impl Fn(&str)) -> bool {
    let Some(root) = folder.parent() else {
        return false;
    };
    if make_private(root).is_err() {
        return false;
    }
    let marked = lock::waited(&root.join("folders.lock"), LOCK_TIMEOUT, || {
        touch(folder, source)?;
        each_folder(root, is_project_folder, |other| {
            if is_unused(other, is_active) {
                let _ = fs::rename(other, format!("{}{RETIRED_SUFFIX}", other.display()));
            }
        });
        std::io::Result::Ok(())
    });
    if !matches!(marked, Some(Ok(()))) {
        return false;
    }
    let retired = |name: &str| name.strip_suffix(RETIRED_SUFFIX).is_some_and(is_project_folder);
    each_folder(root, retired, |folder| {
        let source = source_of(folder);
        unlock_tree(folder);
        if remove_tree(folder).is_ok() {
            if let Some(source) = source.filter(|source| Path::new(source).exists()) {
                after_retire(&source);
            }
        }
    });
    true
}
