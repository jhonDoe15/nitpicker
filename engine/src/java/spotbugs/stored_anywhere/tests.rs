use super::{ASKED, asks, prepare, stores};
use crate::engine::runner::{parse, project_outline};
use crate::engine::{Language, Options};
use crate::java::Java;
use crate::java::spotbugs::nulls::Elsewhere;
use crate::java::types::project::JavaProject;

const FIRST: &str = "package p;
class First {
    int made, set, counted;
    First() { made = 1; }
    void set(Second other) { set = 1; other.shared = 2; unknown().lost = 3; (counted)++; }
}
";
const SECOND: &str = "package p; class Second { int shared; { shared = 1; } Runnable later = () -> { shared = 4; }; }";

#[test]
fn one_reading_of_the_files_answers_every_question_about_stores() {
    let root = std::env::temp_dir().join(format!("nitpicker-engine-stores-{}", std::process::id()));
    std::fs::create_dir_all(&root).expect("dir");
    let paths = [("First.java", FIRST), ("Second.java", SECOND)].map(|(name, text)| {
        let path = root.join(name);
        std::fs::write(&path, text).expect("write");
        path
    });
    let outlines: Vec<_> = paths
        .iter()
        .filter_map(|path| project_outline(parse(path, &Java)?, &Java))
        .collect();
    let project = Java.project(&outlines, &Options::default(), true);
    let project = project.downcast_ref::<JavaProject>().expect("a Java project");
    prepare(project, &Elsewhere::default());
    std::fs::remove_dir_all(&root).expect("removed");

    let stores = stores(project, &Elsewhere::default());
    let key = |class: &str, field: &str| (class.to_string(), field.to_string());
    let mut rewritten: Vec<_> = stores.rewritten.iter().cloned().collect();
    rewritten.sort();
    assert_eq!(
        rewritten,
        [
            key("?", "lost"),
            key("p.First", "counted"),
            key("p.First", "set"),
            key("p.Second", "shared")
        ]
    );
    let writers = |class: &str, field: &str| {
        let mut files: Vec<&str> = stores
            .writers
            .get(&key(class, field))
            .into_iter()
            .flatten()
            .filter_map(|path| path.rsplit('/').next())
            .collect();
        files.sort_unstable();
        files
    };
    assert_eq!(writers("p.First", "made"), ["First.java"]);
    assert_eq!(writers("p.Second", "shared"), ["First.java", "Second.java"]);
    assert_eq!(writers("?", "lost"), ["First.java"]);
    assert!(writers("p.First", "counted").is_empty());
}

const CHANGING: &str = "package p;
class Changing {
    int left;
    void set() { left = 2; }
    int walk(Runnable step) {
        if (left == 1) {
            step.run();
            if (left == 1) { return 2; }
        }
        return 1;
    }
}
";

fn answers(name: &str, run: impl FnOnce(&std::path::Path, &std::path::Path)) -> Vec<bool> {
    let root = std::env::temp_dir().join(format!("nitpicker-engine-stores-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&root).expect("dir");
    let path = root.join("Changing.java");
    std::fs::write(&path, CHANGING).expect("write");
    run(&root, &path);
    std::fs::remove_dir_all(&root).expect("removed");
    let asked = ASKED.lock().expect("asked");
    asked
        .iter()
        .filter(|(file, _)| std::path::Path::new(file) == path)
        .map(|(_, ready)| *ready)
        .collect()
}

#[test]
fn a_run_answers_before_the_first_file_asks() {
    let only = ["_SpotBugs".to_string()];
    let ready = answers("run", |_, path| {
        crate::engine::runner::run(&[path.to_path_buf()], &Java, Some(&only), 0, &Options::default());
    });
    assert!(!ready.is_empty() && ready.iter().all(|ready| *ready), "{ready:?}");
}

#[test]
fn a_module_request_answers_before_the_first_file_asks() {
    let ready = answers("module", |root, path| {
        let family = |name: &str| {
            let arguments = [
                path.to_str(),
                Some("--rules"),
                Some("_SpotBugs"),
                Some("--out"),
                root.join(name).to_str(),
            ]
            .map(|text| text.map(String::from));
            serde_json::json!({ "name": name, "command": "java", "arguments": arguments })
        };
        let request =
            serde_json::json!({ "handBack": root.join("back.json"), "families": [family("one"), family("two")] });
        std::fs::write(root.join("request.json"), request.to_string()).expect("request");
        crate::java::module::serve(&root.join("request.json").display().to_string());
    });
    assert!(ready.len() >= 2 && ready.iter().all(|ready| *ready), "{ready:?}");
}

#[test]
fn a_run_narrowed_to_patterns_that_never_ask_reads_nothing_early() {
    let only = |name: &str| Some(vec![name.to_string()]);
    assert!(asks(None) && asks(only("UC_USELESS_CONDITION")) && asks(only("NP_ALWAYS_NULL")));
    assert!(!asks(only("EI_EXPOSE_REP")));
}
