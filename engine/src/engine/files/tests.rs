use super::{Store, read_in};
use std::path::Path;
use std::sync::Mutex;

fn written(name: &str, text: &str) -> std::path::PathBuf {
    let file = std::env::temp_dir().join(format!("nitpicker-files-{}-{name}", std::process::id()));
    std::fs::write(&file, text).expect("written");
    file
}

fn read(store: &Mutex<Store>, file: &Path) -> Vec<u8> {
    read_in(store, file).expect("read").to_vec()
}

#[test]
fn a_file_is_read_once_until_it_changes() {
    let store = Mutex::new(Store::new(1 << 20));
    let file = written("once", "first");
    assert_eq!(read(&store, &file), b"first");
    assert_eq!(read(&store, &file), b"first");
    std::fs::write(&file, "second!").expect("written");
    assert_eq!(read(&store, &file), b"second!");
    let kept = store.lock().expect("lock");
    assert_eq!((kept.reads, kept.reused, kept.held), (2, 1, 7));
    drop(kept);
    std::fs::remove_file(&file).expect("removed");
    assert!(read_in(&store, &file).is_err());
}

#[test]
fn the_files_used_longest_ago_go_first_when_the_limit_is_passed() {
    let store = Mutex::new(Store::new(10));
    let files = ["a", "b", "c"].map(|name| written(name, "1234"));
    read(&store, &files[0]);
    read(&store, &files[1]);
    read(&store, &files[0]);
    read(&store, &files[2]);
    let kept = store.lock().expect("lock");
    let left: Vec<bool> = files.iter().map(|file| kept.kept.contains_key(file)).collect();
    assert_eq!((left, kept.held), (vec![false, false, true], 4));
    drop(kept);
    assert_eq!(store.lock().expect("lock").drop_oldest(1), (1, 4));
    for file in &files {
        std::fs::remove_file(file).expect("removed");
    }
}

#[cfg(unix)]
#[test]
fn a_file_put_in_its_place_with_the_same_size_and_time_is_read_again() {
    let store = Mutex::new(Store::new(1 << 20));
    let file = written("replaced", "first");
    assert_eq!(read(&store, &file), b"first");
    let time = std::fs::metadata(&file)
        .and_then(|found| found.modified())
        .expect("time");
    let other = written("replacement", "other");
    let opened = std::fs::File::options().write(true).open(&other).expect("opened");
    opened.set_modified(time).expect("set");
    std::fs::rename(&other, &file).expect("renamed");
    assert_eq!(read(&store, &file), b"other");
    std::fs::remove_file(&file).expect("removed");
}
