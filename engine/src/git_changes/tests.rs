use super::{Request, answer, changes};
use std::path::{Path, PathBuf};
use std::process::Command;

fn git(root: &Path, args: &[&str]) {
    let done = Command::new("git")
        .args([
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@localhost",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .current_dir(root)
        .output()
        .expect("git");
    assert!(
        done.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&done.stderr)
    );
}

fn repository(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("nitpicker-git-changes-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("folder");
    git(&root, &["init", "--quiet", "--initial-branch=main"]);
    std::fs::write(root.join("kept.ts"), "export const kept = 1;\n").expect("file");
    std::fs::write(root.join("old.ts"), "export const moved = 'from here';\n").expect("file");
    git(&root, &["add", "."]);
    git(&root, &["commit", "--quiet", "-m", "first"]);
    root
}

fn request(root: &Path, base: &str, capture: bool) -> Request {
    Request {
        root: root.to_string_lossy().into_owned(),
        base: Some(base.to_string()),
        configured_base: None,
        environment: Default::default(),
        staged: false,
        skips: None,
        capture,
        projects: Vec::new(),
        formatted: Vec::new(),
    }
}

#[test]
fn the_working_tree_is_captured_without_new_reports() {
    let root = repository("capture");
    std::fs::rename(root.join("old.ts"), root.join("new.ts")).expect("rename");
    std::fs::create_dir_all(root.join("reports/quality/diff/run")).expect("folder");
    std::fs::write(root.join("reports/quality/diff/run/report.sarif"), "{}").expect("file");
    let found = answer(&request(&root, "HEAD", true)).ok().expect("answer");
    std::fs::remove_dir_all(&root).expect("cleanup");
    assert_ne!(found.working_tree_sha, Some(found.comparison.head_sha.clone()));
    assert_eq!(found.changes.renames, [("old.ts".to_string(), "new.ts".to_string())]);
    assert_eq!(found.changes.touched, ["old.ts", "new.ts"]);
    assert!(found.changes.added.is_empty());
}

#[test]
fn an_unknown_base_without_a_remote_says_so() {
    let root = repository("base");
    let message = answer(&request(&root, "nowhere", false))
        .err()
        .expect("failure")
        .message;
    std::fs::remove_dir_all(&root).expect("cleanup");
    assert!(
        message.starts_with("Cannot resolve base ref \"nowhere\". The repository has no remote"),
        "{message}"
    );
}

#[test]
fn a_clean_tree_is_the_head_itself() {
    let root = repository("clean");
    let found = answer(&request(&root, "HEAD", true)).ok().expect("answer");
    std::fs::remove_dir_all(&root).expect("cleanup");
    assert_eq!(found.working_tree_sha, Some(found.comparison.head_sha.clone()));
    assert!(found.changes.touched.is_empty());
}

#[test]
fn paths_are_normalized_as_the_typescript_does() {
    for (path, expected) in [
        ("a/./b", "a/b"),
        ("./a", "a"),
        ("a\\b", "a/b"),
        ("a/../../b", "../b"),
        ("", "."),
        ("./", ""),
    ] {
        assert_eq!(changes::normalized(path), expected);
    }
}
