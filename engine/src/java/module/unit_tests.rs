use super::*;

fn write(path: &Path, bytes: usize) {
    std::fs::create_dir_all(path.parent().expect("a parent")).expect("folders");
    std::fs::write(path, "x".repeat(bytes)).expect("a file");
}

fn estimated(families: &[&[&str]]) -> u64 {
    let mut counted = Counted::default();
    for family in families {
        counted.arguments(&family.iter().map(|argument| argument.to_string()).collect::<Vec<_>>());
    }
    counted.total().source_bytes
}

fn scratch(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("nitpicker-unit-estimate-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    write(&root.join("main/p/A.java"), 10);
    write(&root.join("main/p/B.java"), 20);
    write(&root.join("test/p/ATest.java"), 400);
    write(&root.join("classes/p/Generated.java"), 8000);
    root
}

#[test]
fn a_folder_the_lists_cover_is_not_read_and_one_they_miss_is() {
    let root = scratch("lists");
    let path = |at: &str| root.join(at).display().to_string();
    let list = path("main.txt");
    std::fs::write(&list, format!("{}\n", path("main/p/A.java"))).expect("the list");
    let (main, test, top) = (path("main"), path("test"), root.display().to_string());
    assert_eq!(estimated(&[&["--files", &list]]), 10);
    assert_eq!(estimated(&[&[&main], &["--files", &list], &[&top]]), 10);
    assert_eq!(estimated(&[&["--files", &list], &[&main, &test]]), 410);
    assert_eq!(estimated(&[&[&main], &[&main, &test]]), 430);
    std::fs::remove_dir_all(&root).expect("cleared");
}

#[test]
fn the_folder_values_of_flags_are_no_source_folders() {
    let root = scratch("flags");
    let (main, classes, top) = (root.join("main"), root.join("classes"), root.display().to_string());
    let (main, classes) = (main.display().to_string(), classes.display().to_string());
    let family = [
        "--jdk",
        &top,
        "--project",
        &top,
        "--custom-rules-root",
        &top,
        "--custom-rules",
        &top,
        "--classes",
        &classes,
        &main,
    ];
    assert_eq!(estimated(&[&family]), 30);
    std::fs::remove_dir_all(&root).expect("cleared");
}
