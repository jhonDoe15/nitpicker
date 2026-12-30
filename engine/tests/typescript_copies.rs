//! `typescript-renamed --copies` leaves the files without a copy out of the tree it writes.
use std::path::{Path, PathBuf};
use std::process::Command;

fn project(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let root = std::env::temp_dir().join(format!("nitpicker-copies-{name}-{}", std::process::id()));
    for (file, text) in files {
        let path = root.join(file);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("folder");
        std::fs::write(path, text).expect("file");
    }
    root
}

fn engine(arguments: &[&str]) -> String {
    let run = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(arguments)
        .output()
        .expect("engine");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    String::from_utf8(run.stdout).expect("text")
}

fn blanked(root: &Path, flags: &[&str]) -> Vec<String> {
    let list = root.join("files.tsv");
    let names = ["a.ts", "b.ts", "c.ts", "broken.ts"];
    let lines = names.map(|name| format!("{}\tsrc/{name}", root.join("src").join(name).display()));
    std::fs::write(&list, lines.join("\n")).expect("list");
    let tree = root.join("tree");
    let (list, shown) = (list.display().to_string(), tree.display().to_string());
    let answer = engine(&[&["typescript-renamed", "--files", &list, "--tree", &shown], flags].concat());
    assert!(
        answer.lines().nth(1).expect("hand back").contains("broken.ts"),
        "{answer}"
    );
    let entries = std::fs::read_dir(tree.join("src")).expect("tree");
    let mut written: Vec<String> = entries
        .map(|entry| entry.expect("entry").file_name().to_string_lossy().into_owned())
        .collect();
    written.sort();
    std::fs::remove_dir_all(&tree).expect("remove");
    written
}

#[test]
fn only_files_with_a_renamed_copy_are_written_when_asked() {
    let files = [
        ("src/a.ts", "const total = price * count + shipping;\n"),
        ("src/b.ts", "const width = left * scale + margin;\n"),
        ("src/c.ts", "class Empty {}\n"),
        ("src/broken.ts", "export function open( {\n"),
    ];
    let root = project("renamed", &files);
    assert_eq!(blanked(&root, &[]), ["a.ts", "b.ts", "c.ts"]);
    assert_eq!(blanked(&root, &["--copies", "8"]), ["a.ts", "b.ts"]);
    std::fs::remove_dir_all(&root).expect("remove");
}
