//! The limits of a project's files and folders, and the rule against scripts in a TypeScript project.
use crate::project::exceptions::Exceptions;
use crate::project::exceptions::sentence::Entry;
use crate::project::glob::ANY;
use crate::project::limits::depth::{self, Wording};
use crate::project::limits::files::{self, File};
use crate::project::limits::{LIMITS, Script, fill, followed_by, threshold};
use crate::project::rows::Row;
use crate::typescript::runner::Project;
use crate::typescript::runner::layout::roots::prefix_alternatives;
use regex::Regex;

const COLOCATED_FOLDERS: [&str; 2] = ["__tests__", "__mocks__"];
const SCRIPT_EXTENSIONS: [&str; 4] = ["js", "jsx", "mjs", "cjs"];

fn code_files(project: &Project) -> Vec<&str> {
    project.code_files(&project.layout.graph_roots)
}

/// The findings on files, lines and folders.
pub fn rows(project: &Project, exceptions: &Exceptions) -> Result<Vec<Row>, String> {
    let is_test = |path: &str| project.layout.is_test_file(path);
    let mut known = std::collections::HashSet::new();
    let entries: Vec<File> = (code_files(project).into_iter())
        .filter(|path| known.insert(*path))
        .map(|path| File {
            path,
            is_test: is_test(path),
        })
        .collect();
    let thresholds = project.policy.at(&["thresholds"]);
    let mut found = files::rows(&entries, |path| project.text(path), (thresholds, exceptions))?;
    let limit = threshold(
        thresholds,
        "folderDepth",
        LIMITS.sizes.folder_depth.limits["typescript"],
    );
    let layers = Regex::new(&format!(
        "^(?:{})(?:[^/]+/)*?features/[^/]+/[^/]+/({ANY}+)$",
        prefix_alternatives(&project.layout.graph_roots)
    ))
    .expect("the folders of a feature");
    let depth = |path: &str| {
        let below = layers.captures(path)?.get(1)?.as_str();
        let (folders, _) = below.rsplit_once('/').unwrap_or_default();
        let folders = folders.split('/').filter(|folder| !folder.is_empty());
        Some(folders.filter(|folder| !COLOCATED_FOLDERS.contains(folder)).count())
    };
    let plural = if limit == 1 { "" } else { "s" };
    let wording = Wording {
        subject: "Folder",
        below: "features/<feature>/<layer>/",
        advice: &format!(
            "Keep files at most {limit} folder{plural} below it, or move them into a feature of their own."
        ),
    };
    found.extend(depth::rows(&entries, (limit, &wording), exceptions, depth));
    Ok(found)
}

fn is_typescript_project(project: &Project) -> bool {
    let is_config = |file: &String| file.rsplit('/').next() == Some("tsconfig.json");
    let mut files = project.files.iter();
    files.any(|file| is_config(file) && !project.layout.is_excluded(file))
}

/// The scripts of a project that has a `tsconfig.json`.
pub fn scripts(project: &Project, exceptions: &Exceptions) -> Vec<Row> {
    if project.policy.is_javascript() || !is_typescript_project(project.live()) {
        return Vec::new();
    }
    let Script { rule, found } = &LIMITS.files.script;
    let row = |file: &str| {
        let (stem, extension) = file.rsplit_once('.')?;
        let is_reported = SCRIPT_EXTENSIONS.contains(&extension)
            && !project.layout.is_test_fixture(file, "")
            && !exceptions.excepts(rule, &[file]);
        if !is_reported {
            return None;
        }
        let typescript = format!("{stem}.{}", if extension == "jsx" { "tsx" } else { "ts" });
        let offered = Entry {
            rule,
            path: file,
            ..Entry::default()
        };
        let filled = fill(found, &[("path", file), ("typescript", &typescript)]);
        let message = followed_by(&filled.message, Some(&offered.sentence()));
        let row = Row::enforceable(rule, file, rule, message).line(1);
        Some(row.allowed_form(filled.form?))
    };
    code_files(project).into_iter().filter_map(row).collect()
}
