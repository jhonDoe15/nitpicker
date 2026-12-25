//! Design tests for new-member-hits-default beyond a switch over names: `if` chains, early returns, nested
//! conditionals, objects told apart by a kind, and sealed types. The base side of each fixture is the same folder
//! without the lines marked `// added`; the line a new member falls to is marked `// falls here`.
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;

const ADDED: &str = "// added";
const MARK: &str = "// falls here";

fn fixture(file: &str) -> String {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/new-member-chains");
    std::fs::read_to_string(folder.join(file)).expect("fixture")
}

fn without_added(source: &str) -> String {
    source
        .lines()
        .filter(|line| !line.ends_with(ADDED))
        .map(|line| format!("{line}\n"))
        .collect()
}

/// Writes one side of the comparison and answers its file list.
fn side(root: &Path, files: &[(&str, String)]) -> PathBuf {
    for (file, text) in files {
        let path = root.join(file);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("folder");
        std::fs::write(path, text).expect("source");
    }
    let list = root.join("files.txt");
    std::fs::write(
        &list,
        files
            .iter()
            .map(|(file, _)| *file)
            .collect::<Vec<_>>()
            .join("\n"),
    )
    .expect("list");
    list
}

/// The lines reported in `judged` when the types in `types` gain their added members.
fn reported(types: &str, judged: &str) -> Vec<u64> {
    let root = std::env::temp_dir().join(format!(
        "np-member-chains-{}-{}",
        std::process::id(),
        judged.replace('/', "-")
    ));
    let _ = std::fs::remove_dir_all(&root);
    let (base, head) = (root.join("base"), root.join("head"));
    let old = side(
        &base,
        &[
            (types, without_added(&fixture(types))),
            (judged, fixture(judged)),
        ],
    );
    let new = side(&head, &[(types, fixture(types)), (judged, fixture(judged))]);
    let out = root.join("out.json");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg("new-members")
        .arg("--root")
        .arg(&head)
        .arg("--files")
        .arg(&new)
        .arg("--base")
        .arg(&base)
        .arg("--base-files")
        .arg(&old)
        .arg("--out")
        .arg(&out)
        .status()
        .expect("engine runs");
    assert!(status.success());
    let report: Value =
        serde_json::from_str(&std::fs::read_to_string(&out).expect("output")).expect("json");
    let _ = std::fs::remove_dir_all(&root);
    let mut lines: Vec<u64> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .filter(|finding| finding["file"] == judged)
        .map(|finding| finding["line"].as_u64().expect("line"))
        .collect();
    lines.sort_unstable();
    lines
}

fn assert_marked(types: &str, judged: &str) {
    let source = fixture(judged);
    let marked: Vec<u64> = (1..)
        .zip(source.lines())
        .filter(|(_, text)| text.ends_with(MARK))
        .map(|(line, _)| line)
        .collect();
    assert_eq!(reported(types, judged), marked, "{judged}");
}

#[test]
fn typescript_chains_that_name_every_earlier_member_are_reported() {
    assert_marked("ts/types.ts", "ts/reported.ts");
}

#[test]
fn java_chains_and_sealed_types_that_name_every_earlier_member_are_reported() {
    assert_marked("java/a/Types.java", "java/a/Reported.java");
}

/// One member told apart from the rest, a fallback that speaks up or works with the value, checks with more
/// conditions or over two values, and types that anyone may add to.
#[test]
fn typescript_chains_that_leave_room_for_a_new_member_are_silent() {
    assert_marked("ts/types.ts", "ts/silent.ts");
}

#[test]
fn java_chains_that_leave_room_for_a_new_member_are_silent() {
    assert_marked("java/a/Types.java", "java/a/Silent.java");
}
