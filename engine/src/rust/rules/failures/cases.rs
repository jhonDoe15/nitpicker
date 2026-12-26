use crate::engine::FileRule;
use crate::engine::finding::Finding;
use crate::engine::source::SourceFile;
use std::path::Path;

const MARK: &str = "//~";
const POSTGRES: &str = "sqlx = { version = \"0.8\", features = [\"postgres\", \"runtime-tokio\"] }\n";

pub struct Case {
    name: String,
    dependencies: String,
    files: Vec<(String, String)>,
}

pub fn case(name: &str, dependencies: &str, files: &[(&str, &str)]) -> Case {
    let files = files
        .iter()
        .map(|(path, text)| (path.to_string(), text.to_string()))
        .collect();
    Case {
        name: name.to_string(),
        dependencies: dependencies.to_string(),
        files,
    }
}

fn cases(text: &str) -> Vec<Case> {
    let mut cases: Vec<Case> = Vec::new();
    for line in text.lines() {
        if let Some(name) = line.strip_prefix("== ") {
            cases.push(case(name, "", &[("src/a.rs", "")]));
            continue;
        }
        let case = cases.last_mut().expect("a case starts with `== name`");
        if let Some(dependency) = line.strip_prefix("## ") {
            case.dependencies.push_str(dependency);
            case.dependencies.push('\n');
        } else if let Some(path) = line.strip_prefix("@@ ") {
            case.files.push((path.to_string(), String::new()));
        } else if let Some((_, text)) = case.files.last_mut() {
            text.push_str(line);
            text.push('\n');
        }
    }
    cases
}

fn marked(case: &Case) -> Vec<(String, usize)> {
    let mut places = Vec::new();
    for (path, text) in &case.files {
        let lines = text.lines().enumerate().filter(|(_, line)| line.contains(MARK));
        places.extend(lines.map(|(at, _)| (path.clone(), at + 1)));
    }
    places.sort();
    places
}

fn write(root: &Path, path: &str, text: &str) {
    let path = root.join(path);
    std::fs::create_dir_all(path.parent().expect("parent")).expect("folder");
    std::fs::write(path, text).expect("file");
}

pub fn found(rule: &dyn FileRule, group: &str, case: &Case) -> Vec<Finding> {
    let root = std::env::temp_dir().join(format!("nitpicker-failures-{}-{group}", std::process::id()));
    let dependencies = if case.dependencies.is_empty() {
        POSTGRES
    } else {
        &case.dependencies
    };
    let package = "[package]\nname = \"demo\"\nedition = \"2021\"\n[dependencies]\n";
    write(&root, "Cargo.toml", &format!("{package}{dependencies}"));
    for (path, text) in &case.files {
        write(&root, path, text);
    }
    let mut found: Vec<Finding> = Vec::new();
    for (path, text) in case.files.iter().filter(|(path, _)| path.ends_with(".rs")) {
        let tree = crate::engine::runner::parse_text(text, &crate::rust::Rust).expect("tree");
        assert!(!tree.root_node().has_error(), "{}: {path} does not parse", case.name);
        let path = root.join(path).to_string_lossy().into_owned();
        let (names, lone_returns, above, patterns) = Default::default();
        rule.check(
            &SourceFile {
                path,
                text: text.clone(),
                tree,
                names,
                lone_returns,
                above,
                patterns,
            },
            &mut found,
        );
    }
    let project: Box<crate::engine::Project> = Box::new(());
    rule.finish(project.as_ref(), &mut found);
    std::fs::remove_dir_all(&root).ok();
    for finding in &mut found {
        let file = Path::new(&finding.file)
            .strip_prefix(&root)
            .expect("a file of the case");
        finding.file = file.to_string_lossy().replace('\\', "/");
    }
    found.sort();
    found
}

pub fn check(rule: fn() -> Box<dyn FileRule>, group: &str, text: &str) {
    let cases = cases(text);
    assert!(!cases.is_empty());
    let mut wrong = Vec::new();
    for (at, case) in cases.iter().enumerate() {
        let found = found(rule().as_ref(), &format!("{group}-{at}"), case);
        let places: Vec<(String, usize)> = found.into_iter().map(|one| (one.file, one.line)).collect();
        let expected = marked(case);
        if places != expected {
            wrong.push(format!("{}: expected {expected:?}, found {places:?}", case.name));
        }
    }
    assert!(
        wrong.is_empty(),
        "{} of {} cases are wrong:\n{}",
        wrong.len(),
        cases.len(),
        wrong.join("\n")
    );
}

pub fn check_silent(rule: fn() -> Box<dyn FileRule>, group: &str, text: &str) {
    assert!(
        cases(text).iter().all(|case| marked(case).is_empty()),
        "a silent case has no mark"
    );
    check(rule, group, text);
}
