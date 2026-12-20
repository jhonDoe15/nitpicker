//! Runs `java-class-edges` on the class files compiled from `tests/fixtures/class-edges` and compares the edges with
//! what the jdeps of JDK 21 printed for the same classes (`tests/expected/class-edges.txt`;
//! `parity/class-edges/refresh.sh` writes both). A later JDK reads class files through the ClassFile API and may
//! print other edges for descriptor-only and annotation references: the command matches JDK 21.
use std::path::{Path, PathBuf};
use std::process::Command;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests")
}

fn temp(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("nitpicker-engine-class-edges-{name}-{}", std::process::id()))
}

fn edges_of(name: &str, folders: &[PathBuf]) -> (i32, String, String) {
    let out = temp(name);
    let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg("java-class-edges")
        .arg("--out")
        .arg(&out)
        .args(folders)
        .output()
        .expect("engine runs");
    let text = std::fs::read_to_string(&out).unwrap_or_default();
    std::fs::remove_file(&out).ok();
    (output.status.code().unwrap_or(-1), text, String::from_utf8_lossy(&output.stderr).into_owned())
}

fn pairs(text: &str) -> Vec<String> {
    let mut lines: Vec<String> = text
        .lines()
        .filter_map(|line| {
            let words: Vec<&str> = line.split_whitespace().collect();
            (words.len() >= 3 && words[1] == "->").then(|| format!("{} -> {}", words[0], words[2]))
        })
        .collect();
    lines.sort();
    lines.dedup();
    lines
}

#[test]
fn edges_equal_those_of_jdeps_on_the_fixtures() {
    let (status, text, stderr) = edges_of("fixtures", &[root().join("fixtures/class-edges/classes")]);
    assert_eq!(status, 0, "{stderr}");
    let expected = std::fs::read_to_string(root().join("expected/class-edges.txt")).expect("expected edges");
    assert_eq!(pairs(&text), pairs(&expected));
}

#[test]
fn a_damaged_class_file_is_left_to_jdeps() {
    let folder = temp("damaged");
    std::fs::create_dir_all(&folder).expect("folder");
    std::fs::write(folder.join("Broken.class"), [0xCA, 0xFE, 0xBA, 0xBE, 0, 0]).expect("class file");
    let (status, text, stderr) = edges_of("damaged-out", &[folder.clone()]);
    std::fs::remove_dir_all(&folder).ok();
    assert_eq!(status, 3, "{stderr}");
    assert_eq!(text, "");
    assert!(stderr.contains("Broken.class"), "{stderr}");
}

#[test]
fn module_info_is_not_a_class_of_the_graph() {
    let folder = temp("module-info");
    std::fs::create_dir_all(&folder).expect("folder");
    std::fs::write(folder.join("module-info.class"), b"not a class file").expect("class file");
    let (status, text, _) = edges_of("module-out", &[folder.clone()]);
    std::fs::remove_dir_all(&folder).ok();
    assert_eq!((status, text.as_str()), (0, ""));
}
