//! The walk against what `gather-initial-sources` keeps, and the extension against Node's `path.posix.extname`.
use super::walk::{Filters, directory, extension};
use crate::typescript::js_regex::JsRegex;
use std::path::Path;

fn filters(skip: &[&str], include_only: Option<&str>) -> Filters<'static> {
    Filters {
        skip: skip
            .iter()
            .map(|pattern| JsRegex::new(pattern, "").expect("pattern"))
            .collect(),
        include_only: include_only.map(|pattern| JsRegex::new(pattern, "").expect("pattern")),
        extensions: [".ts", ".js", ".d.ts"].into_iter().collect(),
    }
}

fn tree(files: &[&str]) -> std::path::PathBuf {
    let root = std::env::temp_dir().join(format!("nitpicker-gather-{}-{}", std::process::id(), files.len()));
    let _ = std::fs::remove_dir_all(&root);
    for file in files {
        let path = root.join(file);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("dir");
        std::fs::write(path, "").expect("file");
    }
    root
}

fn walked(root: &Path, prefix: &str, filters: &Filters) -> Vec<String> {
    let mut files = Vec::new();
    directory(root, prefix, filters, &mut files).expect("walk");
    files.sort();
    files
}

#[test]
fn extensions_follow_node() {
    let cases = [
        ("a.ts", ".ts"),
        ("a/.ts", ""),
        ("a/..ts", ".ts"),
        ("a/...", "."),
        ("a/b.", "."),
        ("x/.eslintrc.js", ".js"),
        ("a/b.d.ts", ".d.ts"),
        ("a/b.d.mts", ".d.mts"),
        ("x.coffee.md", ".coffee.md"),
        ("a.b/c", ""),
        ("a/..", ""),
        ("é.ts", ".ts"),
    ];
    for (path, expected) in cases {
        assert_eq!(extension(path), expected, "{path}");
    }
}

#[test]
fn skips_excluded_entries_and_keeps_scannable_included_files() {
    let root = tree(&[
        "src/a.ts",
        "src/b.md",
        "src/node_modules/x/i.js",
        "src/c.d.ts",
        "src/deep/d.js",
        "lib/e.ts",
    ]);
    let all = walked(&root, "", &filters(&["(?:^|/)node_modules(?:/|$)"], None));
    assert_eq!(all, ["lib/e.ts", "src/a.ts", "src/c.d.ts", "src/deep/d.js"]);
    let only = walked(&root, "./", &filters(&["^\\./lib"], Some("deep|a\\.ts$")));
    assert_eq!(only, ["./src/a.ts", "./src/deep/d.js"]);
    std::fs::remove_dir_all(root).expect("clean");
}

#[cfg(unix)]
#[test]
fn follows_directory_links_and_passes_over_broken_ones() {
    let root = tree(&["real/a.ts", "src/b.ts"]);
    std::os::unix::fs::symlink(root.join("real"), root.join("src/linked")).expect("link");
    std::os::unix::fs::symlink(root.join("gone"), root.join("src/broken.ts")).expect("link");
    assert_eq!(
        walked(&root.join("src"), "src/", &filters(&[], None)),
        ["src/b.ts", "src/linked/a.ts"]
    );
    std::fs::remove_dir_all(root).expect("clean");
}

#[test]
fn gives_up_on_a_directory_it_cannot_read() {
    let mut files = Vec::new();
    let missing = std::env::temp_dir().join("nitpicker-gather-missing-directory");
    assert!(directory(&missing, "", &filters(&[], None), &mut files).is_err());
}
