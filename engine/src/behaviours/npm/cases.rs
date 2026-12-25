use super::super::Answer;
use super::ranges::Spans;
use super::source::{Wanted, answer};
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

const VERSIONS: &str = "<2.0.0 || >=5.0.0 <6.0.0";

#[derive(Deserialize)]
struct RangeCase {
    range: String,
    answer: Answer,
}

#[derive(Deserialize)]
struct SourceCase {
    name: String,
    library: String,
    through: Option<String>,
    source: String,
    files: BTreeMap<String, Value>,
    answer: Answer,
}

static PROJECTS: AtomicUsize = AtomicUsize::new(0);

struct Project(PathBuf);

impl Project {
    fn new() -> Self {
        let count = PROJECTS.fetch_add(1, Ordering::Relaxed);
        Self(std::env::temp_dir().join(format!("nitpicker-behaviours-{}-{count}", std::process::id())))
    }

    fn write(&self, file: &str, content: &str) {
        let path = self.0.join(file);
        std::fs::create_dir_all(path.parent().expect("a parent")).expect("a folder");
        std::fs::write(path, content).expect("a file");
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).ok();
    }
}

#[test]
fn declared_ranges_answer_as_the_shared_cases_say() {
    let cases: Vec<RangeCase> = serde_json::from_str(include_str!(
        "../../../../shared/library-behaviours/fixtures/npm-range-cases.json"
    ))
    .expect("valid");
    let behaviour = Spans::read(VERSIONS).expect("a range");
    for RangeCase { range, answer } in cases {
        assert_eq!(
            Spans::read(&range).map_or(Answer::Unknown, |spans| spans.answer(&behaviour)),
            answer,
            "{range:?}"
        );
    }
}

#[test]
fn source_files_answer_as_the_shared_cases_say() {
    let cases: Vec<SourceCase> = serde_json::from_str(include_str!(
        "../../../../shared/library-behaviours/fixtures/npm-source-cases.json"
    ))
    .expect("valid");
    for SourceCase {
        name,
        library,
        through,
        source,
        files,
        answer: expected,
    } in cases
    {
        let project = Project::new();
        for (file, content) in files {
            project.write(
                &file,
                &content.as_str().map_or_else(|| content.to_string(), str::to_string),
            );
        }
        let wanted = Wanted {
            library: &library,
            versions: VERSIONS,
            through: through.as_deref(),
        };
        assert_eq!(answer(&project.0.join(source), &wanted), expected, "{name}");
    }
}

#[cfg(unix)]
#[test]
fn a_linked_package_uses_the_dependency_beside_its_real_folder() {
    let project = Project::new();
    let store = "node_modules/.pnpm/client@3.0.0/node_modules";
    for (name, version) in [("client", "3.0.0"), ("lib", "5.0.0")] {
        project.write(
            &format!("{store}/{name}/package.json"),
            &format!(r#"{{"name":"{name}","version":"{version}"}}"#),
        );
    }
    std::os::unix::fs::symlink(
        project.0.join(store).join("client"),
        project.0.join("node_modules/client"),
    )
    .expect("a link");
    let wanted = Wanted {
        library: "lib",
        versions: VERSIONS,
        through: Some("client"),
    };
    assert_eq!(answer(&project.0.join("src/a.ts"), &wanted), Answer::Holds);
}
