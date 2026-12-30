use super::policy::Policy;
use super::{Project, Request};
use rayon::prelude::*;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

static FOLDERS: AtomicU32 = AtomicU32::new(0);

struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).expect("the test's folder");
    }
}

fn folder(files: &[(&str, &[u8])]) -> Folder {
    let name = format!(
        "nitpicker-runner-{}-{}",
        std::process::id(),
        FOLDERS.fetch_add(1, Ordering::Relaxed)
    );
    let root = std::env::temp_dir().join(name);
    std::fs::create_dir_all(&root).expect("a folder");
    for (file, text) in files {
        let path = root.join(file);
        std::fs::create_dir_all(path.parent().expect("a parent")).expect("a folder");
        std::fs::write(path, text).expect("a file");
    }
    Folder(root)
}

fn open(root: &Path, listing: &Value, facts: &Value) -> Project {
    let write = |name: &str, value: &Value| {
        let path = root.join(name);
        std::fs::write(&path, value.to_string()).expect("a file");
        path
    };
    let policy = json!({ "exclude": ["src/old/**"], "tools": { "typescript": { "project": "tsconfig.app.json" } } });
    let request = json!({
        "runner": "structure",
        "analyzer": "structure",
        "projectRoot": root,
        "liveProjectRoot": "/live",
        "policy": write("policy.json", &policy),
        "files": write("files.json", &json!({ "all": ["README.md"], "roots": listing, "missing": ["e2e"] })),
        "facts": facts,
    });
    let request = Request::read(&write("request.json", &request)).expect("a request");
    Project::open(request).expect("a project")
}

fn owned(roots: &[&str]) -> Vec<String> {
    roots.iter().map(ToString::to_string).collect()
}

#[test]
fn lists_code_root_by_root() {
    let root = folder(&[]);
    let listing = json!({
        "src": ["src/b.ts", "src/a.md", "src/\u{FF5E}.ts", "src/\u{1F600}.ts", "src/a.ts", "src/old/a.ts", "src/node_modules/p/a.ts"],
        "test": ["test/a.test.ts"],
    });
    let project = open(&root.0, &listing, &json!({}));
    let roots = owned(&["test", "src", "e2e", "test"]);
    assert_eq!(
        project.code_files(&roots),
        [
            "test/a.test.ts",
            "src/a.ts",
            "src/b.ts",
            "src/\u{1F600}.ts",
            "src/\u{FF5E}.ts"
        ]
    );
    assert_eq!(project.existing_roots(&roots), ["test", "src", "test"]);
    assert_eq!(project.files, ["README.md"]);
}

#[test]
fn reads_the_whole_project_once_when_it_is_a_root() {
    let root = folder(&[]);
    let project = open(&root.0, &json!({ ".": ["src/a.ts"], "src": ["src/a.ts"] }), &json!({}));
    assert_eq!(project.code_files(&owned(&["src", "."])), ["src/a.ts"]);
}

#[test]
fn reads_a_text_once_for_all_threads() {
    let root = folder(&[("src/a.ts", b"a\xFFb")]);
    let project = open(&root.0, &json!({}), &json!({}));
    let texts: Vec<_> = (0..64)
        .into_par_iter()
        .map(|_| project.text("src/a.ts").expect("a text"))
        .collect();
    assert_eq!(&*texts[0], "a\u{FFFD}b");
    assert!(texts.iter().all(|text| std::sync::Arc::ptr_eq(text, &texts[0])));
    assert!(
        project
            .text("src/none.ts")
            .expect_err("no text")
            .starts_with("cannot read src/none.ts: ")
    );
}

#[test]
fn finds_the_manifests_around_a_folder() {
    let root = folder(&[
        (
            "package.json",
            br#"{ "devDependencies": { "vitest": "1", "react": "19" } }"#,
        ),
        ("packages/a/package.json", b"[]"),
    ]);
    let project = open(&root.0, &json!({}), &json!({}));
    let folder = root.0.join("packages/a/src");
    let found: Vec<_> = project.manifests(&folder).take(2).collect();
    assert_eq!(found[0].folder, root.0.join("packages/a"));
    assert_eq!(
        (found[0].json.is_none(), found[0].names("dependencies").count()),
        (true, 0)
    );
    assert_eq!(
        found[1].names("devDependencies").collect::<Vec<_>>(),
        ["vitest", "react"]
    );
    assert!(found[1].has("devDependencies") && !found[1].has("dependencies"));
}

#[test]
fn names_a_fact_that_the_request_lacks() {
    let root = folder(&[]);
    let project = open(&root.0, &json!({}), &json!({ "customRules": ["a"] }));
    assert_eq!(project.fact::<Vec<String>>("customRules"), Ok(owned(&["a"])));
    assert_eq!(
        project.fact::<Vec<String>>("stories"),
        Err("the engine is older than this nitpicker: the request has no stories".to_string())
    );
    assert!(project.fact::<u32>("customRules").is_err());
    assert_eq!(
        project.policy.at(&["tools", "typescript", "project"]),
        "tsconfig.app.json"
    );
    assert!(project.policy.at(&["tools", "eslint", "engine"]).is_null());
}

#[test]
fn refuses_a_policy_that_is_no_object() {
    let refused = |text: &str| Policy::parse(text).map(|_| ()).expect_err("no policy");
    assert_eq!(refused("[]"), "must contain a JSON object");
    assert!(refused("{").starts_with("is not valid JSON: "));
    assert!(refused(r#"{ "exclude": "a" }"#).starts_with("has an unexpected value: "));
}
