use super::files;
use std::path::{Path, PathBuf};
use std::process::Command;

struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        drop(std::fs::remove_dir_all(&self.0));
    }
}

fn folder(name: &str, written: &[&str]) -> Folder {
    let root = std::env::temp_dir().join(format!("nitpicker-listing-{name}-{}", std::process::id()));
    for file in written {
        let path = root.join(file);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("folder");
        std::fs::write(path, "x").expect("file");
    }
    Folder(root)
}

fn git(root: &Path, args: &[&str]) {
    let status = Command::new("git").args(args).current_dir(root).output().expect("git");
    assert!(status.status.success(), "git {args:?}");
}

#[test]
fn lists_what_git_tracks_and_does_not_ignore() {
    let at = folder(
        "repository",
        &[
            "src/A.java",
            "src/B.java",
            "src/Gone.java",
            "build/C.java",
            "ignored/D.java",
            "nested/E.java",
            "src/.nitpicker-diff-x/F.java",
            "\u{e000}.java",
            "\u{10000}.java",
        ],
    );
    let root = &at.0;
    git(root, &["init", "-q"]);
    std::fs::write(root.join(".gitignore"), "ignored/\n").expect("ignore");
    git(&root.join("nested"), &["init", "-q"]);
    git(root, &["add", "src/A.java", "src/Gone.java"]);
    std::fs::remove_file(root.join("src/A.java")).expect("remove");
    std::fs::write(root.join("src/A.java"), "y").expect("file");
    std::fs::remove_file(root.join("src/Gone.java")).expect("remove");
    #[cfg(unix)]
    std::os::unix::fs::symlink("B.java", root.join("src/Link.java")).expect("link");

    let listed = files(root, &["build"]).expect("listing");
    assert_eq!(
        listed,
        [
            ".gitignore",
            "src/A.java",
            "src/B.java",
            "\u{10000}.java",
            "\u{e000}.java"
        ]
    );
    assert_eq!(files(&root.join("src"), &[]).expect("listing"), ["A.java", "B.java"]);
}

#[test]
fn walks_a_folder_without_a_repository() {
    let at = folder(
        "walk",
        &["a/A.java", "a/target/B.java", "nested/.git/HEAD", "nested/C.java"],
    );
    assert_eq!(files(&at.0, &["target"]).expect("listing"), ["a/A.java"]);
    assert_eq!(
        files(&at.0.join("missing"), &[]).expect("listing"),
        Vec::<String>::new()
    );
}
