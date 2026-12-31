use std::io::Write as _;
use std::path::{Path, PathBuf};

use serde_json::json;

use super::{Check, Request, answer};

fn folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("nitpicker-check-keys-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("a temporary folder");
    folder
}

fn key(values: &str, paths: &[&Path], build: &str) -> String {
    let request = Request {
        base: json!("base"),
        checks: vec![Check {
            name: "check".to_owned(),
            values: json!(values),
            paths: paths.iter().map(|path| path.display().to_string()).collect(),
        }],
    };
    answer(&request, build).keys["check"].clone()
}

fn jar(path: &Path, content: &str, year: u16) {
    let time = zip::DateTime::from_date_and_time(year, 1, 1, 0, 0, 0).expect("a date");
    let options = zip::write::SimpleFileOptions::default().last_modified_time(time);
    let mut writer = zip::ZipWriter::new(std::fs::File::create(path).expect("a jar"));
    writer.start_file("A.class", options).expect("an entry");
    writer.write_all(content.as_bytes()).expect("its content");
    writer.finish().expect("a finished jar");
}

#[test]
fn a_changed_value_build_or_file_changes_the_key() {
    let root = folder("values");
    let file = root.join("A.java");
    std::fs::write(&file, "class A {}").expect("a source");
    let first = key("a", &[&file], "build");
    assert_eq!(first, key("a", &[&file], "build"));
    assert_ne!(first, key("b", &[&file], "build"));
    assert_ne!(first, key("a", &[&file], "other"));
    std::fs::write(&file, "class B {}").expect("a source");
    assert_ne!(first, key("a", &[&file], "build"));
}

#[test]
fn an_added_renamed_or_removed_file_changes_a_folder() {
    let root = folder("folder");
    let absent = key("a", &[&root.join("classes")], "build");
    let classes = root.join("classes");
    std::fs::create_dir_all(&classes).expect("a class folder");
    let empty = key("a", &[&classes], "build");
    assert_ne!(absent, empty);
    std::fs::write(classes.join("A.class"), "a").expect("a class");
    let one = key("a", &[&classes], "build");
    assert_ne!(empty, one);
    std::fs::rename(classes.join("A.class"), classes.join("B.class")).expect("renamed");
    assert_ne!(one, key("a", &[&classes], "build"));
}

#[test]
fn a_jar_rebuilt_with_new_times_keeps_its_key() {
    let root = folder("jar");
    let path = root.join("a.jar");
    jar(&path, "a", 2000);
    let first = key("a", &[&path], "build");
    jar(&path, "a", 2020);
    assert_eq!(first, key("a", &[&path], "build"));
    jar(&path, "b", 2020);
    assert_ne!(first, key("a", &[&path], "build"));
}

#[cfg(unix)]
#[test]
fn an_unreadable_path_leaves_its_check_without_a_key() {
    let root = folder("unread");
    let file = root.join("A.java");
    std::fs::write(&file, "class A {}").expect("a source");
    let request = Request {
        base: json!(null),
        checks: vec![Check {
            name: "check".to_owned(),
            values: json!(null),
            paths: vec![file.join("below").display().to_string()],
        }],
    };
    let found = answer(&request, "build");
    assert!(found.keys.is_empty());
    assert!(found.unread.contains_key("check"));
}
