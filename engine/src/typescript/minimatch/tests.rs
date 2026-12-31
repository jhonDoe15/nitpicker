use super::{Glob, Names, files_named};
use std::fs;
use std::path::PathBuf;

/// Lines of `[glob, [[path, matches, matches without its !], ...]]`, written by ESLint's own minimatch, or
/// `[glob, null]` for a glob it throws on.
fn wrong(cases: &str) -> Vec<String> {
    let mut wrong = Vec::new();
    for line in cases.lines() {
        let case: serde_json::Value = serde_json::from_str(line).expect("a case");
        let text = case[0].as_str().expect("a glob");
        let glob = Glob::new(text);
        if glob.is_none() != case[1].is_null() {
            wrong.push(format!("{text}: read {}, unlike ESLint", glob.is_some()));
        }
        let Some(glob) = glob else { continue };
        for row in case[1].as_array().into_iter().flatten() {
            let path = row[0].as_str().expect("a path");
            let flipped = glob.matches_flipped(&Names::of(path));
            let given = (flipped.map(|flipped| glob.is_hit(flipped)), flipped);
            if given != (row[1].as_bool(), row[2].as_bool()) {
                wrong.push(format!("{text} on {path}: {given:?}, not {} {}", row[1], row[2]));
            }
        }
    }
    wrong
}

#[test]
fn answers_as_eslint_does() {
    let cases = std::env::var("NITPICKER_GLOB_CASES").map(|path| std::fs::read_to_string(path).expect("cases"));
    let wrong = wrong(cases.as_deref().unwrap_or(include_str!("cases.jsonl")));
    assert!(
        wrong.is_empty(),
        "{} wrong, such as\n{}",
        wrong.len(),
        wrong[..wrong.len().min(40)].join("\n")
    );
}

/// A folder with the files a walk has to tell apart, gone when the test ends.
struct Tree(PathBuf);

impl Tree {
    fn new(name: &str) -> Tree {
        let root = std::env::temp_dir().join(format!("nitpicker-{name}-{}", std::process::id()));
        for file in [
            "a.ts",
            "b.tsx",
            ".hidden.ts",
            "src/c.ts",
            "src/c.test.ts",
            "src/deep/d.ts",
            ".config/e.ts",
            "src/.cache/f.ts",
            "node_modules/g.ts",
            "src/node_modules/h.ts",
            "[id]/i.ts",
            "README.md",
        ] {
            let path = root.join(file);
            fs::create_dir_all(path.parent().expect("a folder")).expect("folder");
            fs::write(path, "").expect("file");
        }
        Tree(root)
    }
}

impl Drop for Tree {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn found(tree: &Tree, globs: &[&str]) -> Vec<String> {
    let globs: Vec<String> = globs.iter().map(|glob| glob.to_string()).collect();
    files_named(&tree.0, &globs).expect("readable globs")
}

/// The expected files are what `globSync` of node answers.
#[test]
fn finds_the_files_node_finds() {
    let tree = Tree::new("named-files");
    let cases: [(&[&str], &[&str]); 10] = [
        (
            &["src/**"],
            &["src", "src/c.test.ts", "src/c.ts", "src/deep", "src/deep/d.ts"],
        ),
        (
            &["**/*.ts"],
            &["[id]/i.ts", "a.ts", "src/c.test.ts", "src/c.ts", "src/deep/d.ts"],
        ),
        (
            &["**/*.{ts,tsx}"],
            &[
                "[id]/i.ts",
                "a.ts",
                "b.tsx",
                "src/c.test.ts",
                "src/c.ts",
                "src/deep/d.ts",
            ],
        ),
        (&["*.ts", "src/*.ts"], &["a.ts", "src/c.test.ts", "src/c.ts"]),
        (&[".config/**/*.ts"], &[".config/e.ts"]),
        (&["**/.*/*.ts"], &[".config/e.ts", "src/.cache/f.ts"]),
        (&["\\[id\\]/*.ts"], &[]),
        (&["[id]/*.ts"], &[]),
        (&["src/!(*.test).ts"], &["src/c.ts"]),
        (&["missing/*.ts", "a.ts"], &["a.ts"]),
    ];
    for (globs, expected) in cases {
        assert_eq!(found(&tree, globs), expected, "{globs:?}");
    }
}

#[cfg(unix)]
#[test]
fn only_a_folder_that_is_named_is_followed_through_a_link() {
    let tree = Tree::new("linked-files");
    std::os::unix::fs::symlink(tree.0.join("src/deep"), tree.0.join("linked")).expect("link");
    assert_eq!(found(&tree, &["linked/*.ts"]), ["linked/d.ts"]);
    assert!(found(&tree, &["l*/*.ts"]).is_empty());
}

#[cfg(unix)]
#[test]
fn a_link_is_found_only_when_its_file_is_there() {
    let tree = Tree::new("lost-links");
    std::os::unix::fs::symlink(tree.0.join("a.ts"), tree.0.join("src/there.ts")).expect("link");
    std::os::unix::fs::symlink("gone", tree.0.join("src/lost.ts")).expect("link");
    assert_eq!(found(&tree, &["src/{there,lost}.ts"]), ["src/there.ts"]);
    assert_eq!(found(&tree, &["src/*re.ts", "src/lo*.ts"]), ["src/there.ts"]);
}
