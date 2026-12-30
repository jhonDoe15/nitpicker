use super::Globber;
use super::paths::{dirname, normalize, relative};

fn tree(name: &str, files: &[(&str, &str)]) -> String {
    crate::typescript::knip::forget();
    let dir = std::env::temp_dir().join(format!("knip-files-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for (file, text) in files {
        let path = dir.join(file);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("dir");
        std::fs::write(path, text).expect("write");
    }
    std::fs::create_dir_all(dir.join(".git")).expect("git");
    std::fs::canonicalize(&dir)
        .expect("real")
        .to_string_lossy()
        .into_owned()
}

fn names(cwd: &str, paths: &[String]) -> Vec<String> {
    paths.iter().map(|path| relative(cwd, path)).collect()
}

#[test]
fn node_paths() {
    assert_eq!(dirname("/a//b"), "/a/");
    assert_eq!(dirname("//a"), "//");
    assert_eq!(dirname("a"), ".");
    assert_eq!(normalize("./"), "./");
    assert_eq!(normalize("a/./b/."), "a/b");
    assert_eq!(relative("/r", "/r"), ".");
}

#[test]
fn project_glob_leaves_gitignored_folders_out() {
    let files = [
        (".gitignore", "dist/\n*.log\n!keep.log\n"),
        ("src/a.ts", ""),
        ("dist/b.js", ""),
        ("src/c.log", ""),
        ("keep.log", ""),
        ("node_modules/x/i.js", ""),
        ("sub/.gitignore", "gen\n"),
        ("sub/gen/d.ts", ""),
        ("sub/e.ts", ""),
    ];
    let cwd = tree("project", &files);
    let globber = Globber::new(&cwd).expect("gitignores");
    let patterns = vec!["**/*.{ts,js,log}".to_string()];
    let found = globber.glob(&cwd, &patterns, true).expect("glob");
    assert_eq!(names(&cwd, &found), ["keep.log", "src/a.ts", "sub/e.ts"]);
    let all = globber.glob(&cwd, &patterns, false).expect("glob");
    assert_eq!(
        names(&cwd, &all),
        [
            "dist/b.js",
            "keep.log",
            "src/a.ts",
            "src/c.log",
            "sub/e.ts",
            "sub/gen/d.ts"
        ]
    );
    assert_eq!(globber.is_ignored(&format!("{cwd}/sub/gen/d.ts")), Some(true));
    std::fs::remove_dir_all(&cwd).expect("clean");
}

#[test]
fn gitignores_in_ignored_folders_are_not_read() {
    let files = [
        (".gitignore", "**/!(a)/*.js\n"),
        ("app/.gitignore", "*/\n"),
        ("app/b/a/.gitignore", "!keep.js/x.js\n"),
        ("app/pkg/x.js/i.ts", ""),
        ("app/c.ts", ""),
    ];
    let cwd = tree("order", &files);
    let globber = Globber::new(&cwd).expect("gitignores");
    let found = globber.glob(&cwd, &["**/*.ts".to_string()], true).expect("glob");
    assert_eq!(names(&cwd, &found), ["app/c.ts"]);
    std::fs::remove_dir_all(&cwd).expect("clean");
}
