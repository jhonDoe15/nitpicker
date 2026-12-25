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
    (
        output.status.code().unwrap_or(-1),
        text,
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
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
    let (status, text, stderr) = edges_of("damaged-out", std::slice::from_ref(&folder));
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
    let (status, text, _) = edges_of("module-out", std::slice::from_ref(&folder));
    std::fs::remove_dir_all(&folder).ok();
    assert_eq!((status, text.as_str()), (0, ""));
}

fn patched(from: &[u8], to: &[u8], name: &str) -> PathBuf {
    let source = root().join("fixtures/class-edges/classes/fx/Nested$Base.class");
    let mut bytes = std::fs::read(source).expect("class file");
    let at = bytes
        .windows(from.len())
        .position(|window| window == from)
        .expect("signature text");
    bytes[at..at + to.len()].copy_from_slice(to);
    let folder = temp(name);
    std::fs::create_dir_all(&folder).expect("folder");
    std::fs::write(folder.join("Patched.class"), bytes).expect("class file");
    folder
}

#[test]
fn a_garbled_signature_ends_the_run_with_the_graph_or_a_hand_back() {
    for (index, to) in [b"<T;Ljava".as_slice(), b"<T:Ljava".as_slice(), b"<TLjava".as_slice()]
        .iter()
        .enumerate()
    {
        let folder = patched(b"<T:Ljava", to, &format!("garbled{index}"));
        let (status, _, stderr) = edges_of(&format!("garbled-out{index}"), std::slice::from_ref(&folder));
        std::fs::remove_dir_all(&folder).ok();
        assert!(status == 0 || status == 3, "{status}: {stderr}");
    }
}

#[test]
fn a_folder_that_does_not_exist_is_left_to_jdeps() {
    let (status, text, stderr) = edges_of("missing-out", &[temp("missing")]);
    assert_eq!((status, text.as_str()), (3, ""));
    assert!(stderr.contains("is not a folder"), "{stderr}");
}

#[cfg(unix)]
#[test]
fn a_linked_class_file_is_read() {
    let folder = temp("linked");
    std::fs::create_dir_all(&folder).expect("folder");
    let class = root().join("fixtures/class-edges/classes/fx/Mark.class");
    std::os::unix::fs::symlink(class, folder.join("Mark.class")).expect("link");
    let (status, text, stderr) = edges_of("linked-out", std::slice::from_ref(&folder));
    std::fs::remove_dir_all(&folder).ok();
    assert_eq!(status, 0, "{stderr}");
    assert!(
        text.contains("   fx.Mark -> java.lang.annotation.Retention   classes\n"),
        "{text}"
    );
}

#[test]
fn a_line_is_the_class_the_target_and_classes() {
    let (_, text, _) = edges_of("format", &[root().join("fixtures/class-edges/classes")]);
    assert_eq!(text.lines().next(), Some("   fx.Mark -> java.lang.Class   classes"));
}
