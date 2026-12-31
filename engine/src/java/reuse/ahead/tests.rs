use super::{checked, compute};
use std::path::PathBuf;

struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        drop(std::fs::remove_dir_all(&self.0));
    }
}

fn write(at: &Folder, file: &str, text: &str) {
    let path = at.0.join(file);
    std::fs::create_dir_all(path.parent().expect("parent")).expect("folder");
    std::fs::write(path, text).expect("file");
}

#[test]
fn answers_for_a_planned_run_and_tells_when_a_source_changed() {
    let at = Folder(std::env::temp_dir().join(format!("nitpicker-reuse-ahead-{}", std::process::id())));
    write(&at, "p/a/src/A.java", "package a;\npublic class A {}\n");
    write(
        &at,
        "p/b/src/B.java",
        "package b;\nimport a.A;\npublic class B { A held; }\n",
    );
    write(&at, "p/b/src/test/T.java", "package b;\npublic class T {}\n");
    let module = |name: &str| {
        serde_json::json!({
            "key": name, "dir": name,
            "manifest": {
                "sourceRoots": [format!("{name}/src")],
                "testSourceRoots": [format!("{name}/src/test")],
                "published": name == "a",
            },
        })
    };
    write(
        &at,
        "plan.json",
        &serde_json::json!([module("b"), module("a")]).to_string(),
    );
    let root = at.0.join("p");
    let request = serde_json::json!({"projectRoot": root, "planFile": at.0.join("plan.json")});
    write(&at, "run/request.json", &request.to_string());
    let folder = at.0.join("run");
    compute(&folder).expect("computed");
    let answer = std::fs::read_to_string(folder.join("reuse.jsonl")).expect("answer");
    assert!(answer.contains("\"modules\""), "{answer}");
    let module = |name: &str, published: bool| serde_json::json!({"qualifier": name, "sourceRoots": [format!("{name}/src")], "published": published});
    let actual = serde_json::json!({"projectRoot": root, "projects": [module("a", true), module("b", false)]});
    write(&at, "actual.json", &actual.to_string());
    let is_same = || {
        let text = |file: &str| at.0.join(file).to_string_lossy().into_owned();
        checked(&folder, &text("actual.json"), &text("same.json")).expect("checked");
        std::fs::read_to_string(at.0.join("same.json")).expect("answer")
    };
    assert_eq!(is_same(), "true");
    write(&at, "p/a/src/A.java", "package a;\npublic class A { int added; }\n");
    assert_eq!(is_same(), "false");
}
