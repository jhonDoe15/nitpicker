//! Projects written to disk, for the tests of what the typed checks work out before and after the compiler answers.
mod config;
mod model;
mod unavailable;
mod unused;
mod workspace;

use super::workspace::Workspace;
use super::workspace::entries::Sources;
use super::workspace::places::{Places, Repository};
use crate::typescript::runner::{Project, Request};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

static FOLDERS: AtomicU32 = AtomicU32::new(0);
const PRIVATE: &str = r#"{ "name": "app", "private": true }"#;

/// A folder of files with one project in it, removed at the end of the test.
struct Case {
    top: PathBuf,
    project: Project,
}

impl Drop for Case {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.top).expect("the test's folder");
    }
}

/// The project in `folder`, which may be empty for the whole of what is written. The run has no compiler.
fn case(folder: &str, files: &[(&str, &str)], policy: &Value) -> Case {
    let number = FOLDERS.fetch_add(1, Ordering::Relaxed);
    let top = std::env::temp_dir().join(format!("nitpicker-typed-{}-{number}", std::process::id()));
    let write = |file: &str, text: &str| {
        let path = top.join(file);
        std::fs::create_dir_all(path.parent().expect("a parent")).expect("a folder");
        std::fs::write(&path, text).expect("a file");
        path.canonicalize().expect("a real path")
    };
    for (file, text) in files {
        write(file, text);
    }
    let top = top.canonicalize().expect("a real path");
    let root = if folder.is_empty() {
        top.clone()
    } else {
        top.join(folder)
    };
    let prefix = if folder.is_empty() {
        String::new()
    } else {
        format!("{folder}/")
    };
    let mut listed: Vec<&str> = files
        .iter()
        .filter_map(|(file, _)| file.strip_prefix(&prefix))
        .collect();
    listed.sort_unstable();
    let listing = json!({ "all": listed, "roots": {}, "missing": [] });
    let request = json!({
        "runner": "structure",
        "analyzer": "structure",
        "projectRoot": root,
        "liveProjectRoot": root,
        "policy": write(".git/policy.json", &policy.to_string()),
        "files": write(".git/files.json", &listing.to_string()),
        "facts": { "typed": { "config": "tsconfig.json", "unavailable": "no compiler" } },
    });
    let request = Request::read(&write(".git/request.json", &request.to_string())).expect("a request");
    Case {
        project: Project::open(request).expect("a project"),
        top,
    }
}

impl Case {
    fn places(&self) -> Places<'_> {
        Places::new(&self.project, Repository::default()).expect("the places")
    }

    fn workspace(&self) -> Workspace {
        Workspace::of(&self.places()).expect("the workspace")
    }

    fn sources(&self) -> Sources {
        Sources::of(&self.project).expect("the sources")
    }

    /// A path in the case's folder, as the checks name it.
    fn path(&self, file: &str) -> String {
        self.top.join(file).to_str().expect("a path").to_string()
    }

    fn below<Name: AsRef<str>>(&self, files: &[Name]) -> Vec<String> {
        let top = format!("{}/", self.top.display());
        (files.iter())
            .map(|file| file.as_ref().strip_prefix(&top).unwrap_or(file.as_ref()).to_string())
            .collect()
    }
}
