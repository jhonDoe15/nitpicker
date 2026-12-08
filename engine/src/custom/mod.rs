//! Rules a project writes in YAML or JSON files, without Rust: read, checked and compiled once per run.
pub mod language;
pub mod matcher;
pub mod rule;
mod tree;
pub mod typescript;

use rule::Rule;
use std::path::{Path, PathBuf};
use tree::At;

pub const EXTENSIONS: &[&str] = &["yaml", "yml", "json"];

/// A problem with a rule file, shown as `file:line:column: message`.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Problem {
    pub file: String,
    pub at: At,
    pub message: String,
}

impl std::fmt::Display for Problem {
    fn fmt(&self, out: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(out, "{}:{}:{}: {}", self.file, self.at.line, self.at.column, self.message)
    }
}

pub struct Loaded {
    pub rules: Vec<(String, Rule)>,
    pub problems: Vec<Problem>,
}

fn collect(path: &Path, found: &mut Vec<PathBuf>, problems: &mut Vec<Problem>) {
    if path.is_file() {
        found.push(path.to_path_buf());
        return;
    }
    if !path.is_dir() {
        let file = path.display().to_string();
        problems.push(Problem { file, at: At { line: 1, column: 1 }, message: "no such file or folder".into() });
        return;
    }
    let skipped = |entry: &walkdir::DirEntry| {
        let name = entry.file_name().to_string_lossy();
        entry.depth() > 0 && entry.file_type().is_dir() && (name.starts_with('.') || name == "node_modules")
    };
    let mut listed: Vec<PathBuf> = walkdir::WalkDir::new(path)
        .follow_links(true)
        .into_iter()
        .filter_entry(|entry| !skipped(entry))
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_file())
        .map(|entry| entry.into_path())
        .filter(|file| rule_file(file))
        .collect();
    listed.sort();
    found.extend(listed);
}

fn rule_file(path: &Path) -> bool {
    let extension = path.extension().and_then(|extension| extension.to_str()).unwrap_or_default().to_ascii_lowercase();
    EXTENSIONS.contains(&extension.as_str())
}

/// Reads every rule file named or found under the folders named, and keeps the rules that have no problem.
pub fn load(paths: &[PathBuf]) -> Loaded {
    let (mut files, mut problems) = (Vec::new(), Vec::new());
    for path in paths {
        collect(path, &mut files, &mut problems);
    }
    let mut seen = std::collections::HashSet::new();
    files.retain(|file| seen.insert(file.canonicalize().unwrap_or_else(|_| file.clone())));
    let mut rules: Vec<(String, Rule)> = Vec::new();
    for path in files {
        let file = path.display().to_string();
        let mut problem = |at: At, message: String| problems.push(Problem { file: file.clone(), at, message });
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) => {
                problem(At { line: 1, column: 1 }, format!("cannot read the file: {error}"));
                continue;
            }
        };
        let json = path.extension().is_some_and(|extension| extension.eq_ignore_ascii_case("json"));
        let read = tree::read(&text, json).map_err(|problem| vec![problem]).and_then(|(document, mut found)| match rule::read(&document) {
            Ok(rule) if found.is_empty() => Ok(rule),
            Ok(_) => Err(found),
            Err(more) => {
                found.extend(more);
                Err(found)
            }
        });
        match read {
            Ok(rule) => match rules.iter().find(|(_, seen)| seen.id == rule.id) {
                Some((other, seen)) => problem(rule.at, format!("rule id `{}` is also used by {other}:{}:{}", rule.id, seen.at.line, seen.at.column)),
                None => rules.push((file.clone(), rule)),
            },
            Err(found) => found.into_iter().for_each(|(at, message)| problem(at, message)),
        }
    }
    problems.sort();
    Loaded { rules, problems }
}

/// `check-rules <file or folder>...`: prints each problem as `file:line:column: message` and exits 2 when there is
/// one, else prints how many rules it read and exits 0.
pub fn check_rules(args: &[String]) {
    if args.is_empty() || args.iter().any(|arg| arg == "--help") {
        eprintln!("usage: nitpicker-engine check-rules <rule file or folder>...");
        std::process::exit(if args.is_empty() { 2 } else { 0 });
    }
    let loaded = load(&args.iter().map(PathBuf::from).collect::<Vec<_>>());
    for problem in &loaded.problems {
        println!("{problem}");
    }
    if !loaded.problems.is_empty() {
        std::process::exit(2);
    }
    let files = loaded.rules.iter().map(|(file, _)| file).collect::<std::collections::BTreeSet<_>>().len();
    eprintln!("{} rules in {files} files, no problems", loaded.rules.len());
}
