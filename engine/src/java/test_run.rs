//! Runs one rule over a small project on this thread, for tests that count how much work a run does.
use crate::engine::finding::Finding;
use crate::engine::runner::{parse, project_outline};
use crate::engine::{FileRule, Language, Options};
use crate::java::Java;

pub fn run(name: &str, sources: &[(&str, String)], rule: &dyn FileRule) -> Vec<Finding> {
    let root = std::env::temp_dir().join(format!("nitpicker-engine-run-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("p")).expect("dir");
    let paths: Vec<_> = sources.iter().map(|(file, _)| root.join("p").join(file)).collect();
    for (path, (_, text)) in paths.iter().zip(sources) {
        std::fs::write(path, text).expect("write");
    }
    let outlines: Vec<_> = paths
        .iter()
        .filter_map(|path| project_outline(parse(path, &Java)?, &Java))
        .collect();
    let project = Java.project(&outlines, &Options::default(), true);
    rule.prepare(&*project);
    let mut found = Vec::new();
    for path in &paths {
        rule.check_in(&parse(path, &Java).expect("parsed"), &*project, &mut found);
    }
    let _ = std::fs::remove_dir_all(&root);
    found
}
