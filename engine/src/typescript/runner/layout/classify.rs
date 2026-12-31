//! The questions a runner asks about one path.
use super::roots::{below_root, is_project_root, prefix_alternatives, to_posix, under_root};
use super::test_files::TestMatcher;
use super::{END_TO_END_ROOT, Layout, SOURCE_TEST_DIRECTORIES, TEST_SUPPORT_DIRECTORY};
use crate::project::glob::{ANY, Globs};
use crate::typescript::runner::policy::TestFiles;
use regex::Regex;
use std::collections::HashSet;
use std::path::{Component, Path, PathBuf};
use std::sync::LazyLock;

const TEST_NAME_SUFFIXES: &str = "test|spec|e2e-spec";
const DECLARATIONS: &str = ".d.ts";

static DEPENDENCY: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?:^|/)(?:node_modules|\.yarn)(?:/|$)"));
static FIXTURE: LazyLock<Regex> = LazyLock::new(|| {
    pattern(concat!(
        r"(?:^|/)(?:(?:fixtures|__fixtures__|__testfixtures__|test-cases|testdata)/",
        r"|(?:[^/]+\.test/(?:actual|expected)\.[^/]+",
        r"|[^/]+\.(?:actual|expected)\.[^/]+|[^/]+\.(?:bundle|min)\.[cm]?js)$)"
    ))
});

fn pattern(source: &str) -> Regex {
    Regex::new(source).expect("a pattern of the layout")
}

fn patterns_joined(sources: &[String]) -> Regex {
    pattern(&format!("(?:{})", sources.join(")|(?:")))
}

/// What the classifiers are built from.
pub struct Basis<'l> {
    /// The project's folder.
    pub root: &'l Path,
    pub source_roots: &'l [String],
    pub test_roots: &'l [String],
    pub extensions: &'l [String],
    pub colocated_tests: bool,
    pub hidden_globs: &'l [String],
    pub generated_files: &'l [String],
    pub test_files: &'l TestFiles,
}

pub struct Classifiers {
    root: PathBuf,
    code: Regex,
    source: Regex,
    test: Regex,
    /// The path up to a folder of test inputs.
    inputs: Regex,
    excluded: Globs,
    runner: TestMatcher,
    generated: HashSet<String>,
}

fn test_pattern(basis: &Basis, sources: &str, suffix: &str) -> Regex {
    let named: Vec<String> = basis
        .test_roots
        .iter()
        .filter(|root| !is_project_root(root))
        .map(|root| regex::escape(root))
        .collect();
    let mut alternatives = Vec::new();
    if named.len() < basis.test_roots.len() {
        alternatives.push("^".to_string());
    }
    if !named.is_empty() {
        alternatives.push(format!("^(?:{})/", named.join("|")));
    }
    alternatives.push(format!(r"^(?:{sources}){ANY}*\.(?:{TEST_NAME_SUFFIXES})\.{suffix}"));
    let folders = SOURCE_TEST_DIRECTORIES.join("|");
    alternatives.push(format!("^(?:{sources})(?:{ANY}*/)?(?:{folders})/"));
    if basis.colocated_tests {
        alternatives.push(format!("^(?:{sources})(?:{ANY}*/)?{TEST_SUPPORT_DIRECTORY}/"));
    }
    patterns_joined(&alternatives)
}

/// The path without `.`, `..` and doubled separators, read from its text alone.
fn lexical(path: &Path) -> PathBuf {
    path.components().fold(PathBuf::new(), |mut clean, part| {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                clean.pop();
            }
            other => clean.push(other),
        }
        clean
    })
}

impl Classifiers {
    pub fn new(basis: &Basis) -> Result<Classifiers, String> {
        let sources = prefix_alternatives(basis.source_roots);
        let suffix = format!("(?:{})$", basis.extensions.join("|"));
        let test_roots = basis.test_roots.iter().map(|root| regex::escape(root));
        let locations: Vec<String> = ["__tests__".to_string()].into_iter().chain(test_roots).collect();
        let locations = locations.join("|");
        Ok(Classifiers {
            root: lexical(basis.root),
            code: pattern(&format!(r"\.{suffix}")),
            source: pattern(&format!(r"^(?:{sources}){ANY}*\.{suffix}")),
            test: test_pattern(basis, &sources, &suffix),
            inputs: pattern(&format!(
                "(?:^|/)(?:{locations})/(?:{ANY}*/)?(?:__fixtures__|fixtures)/$"
            )),
            excluded: Globs::new(basis.hidden_globs)?,
            runner: TestMatcher::new(basis.test_files)?,
            generated: basis.generated_files.iter().cloned().collect(),
        })
    }
}

impl Layout {
    fn asks(&self) -> &Classifiers {
        &self.classifiers
    }

    pub fn is_excluded(&self, file: &str) -> bool {
        self.asks().excluded.is_match(&to_posix(file))
    }

    pub fn is_generated_path(&self, file: &str) -> bool {
        let file = to_posix(file);
        DEPENDENCY.is_match(&file) || self.asks().generated.contains(&*file)
    }

    pub fn is_fixture_path(&self, file: &str) -> bool {
        FIXTURE.is_match(&to_posix(file))
    }

    /// Whether the path is under a test root or named like a test, whatever its extension.
    pub fn is_test_path(&self, file: &str) -> bool {
        self.asks().test.is_match(&to_posix(file))
    }

    /// Whether the project's test runner collects the path.
    pub fn is_runner_test_file(&self, file: &str) -> bool {
        self.asks().runner.is_match(&to_posix(file))
    }

    pub fn is_test_file(&self, file: &str) -> bool {
        let (asks, file) = (self.asks(), to_posix(file));
        asks.code.is_match(&file)
            && !file.ends_with(DECLARATIONS)
            && (asks.test.is_match(&file) || (asks.source.is_match(&file) && asks.runner.is_match(&file)))
    }

    /// A test file that the runner collects, not a helper beside it.
    pub fn is_runnable_test_file(&self, file: &str) -> bool {
        self.is_test_file(file) && self.is_runner_test_file(file)
    }

    pub fn is_source_file(&self, file: &str) -> bool {
        let file = to_posix(file);
        self.asks().source.is_match(&file)
            && !file.ends_with(DECLARATIONS)
            && !self.is_generated_path(&file)
            && !self.is_excluded(&file)
            && !self.is_test_file(&file)
    }

    /// `is_source_file` for a file of another folder, read as if `root` were the first source root.
    pub fn is_source_under_root(&self, file: &str, root: &str) -> bool {
        let (file, root) = (to_posix(file), to_posix(root));
        let base = root.strip_suffix('/').unwrap_or(&root);
        below_root(&file, base).is_some_and(|below| self.is_source_file(&under_root(&self.source_root, below)))
            && !self.is_excluded(&file)
    }

    /// A file below a fixture folder of the tests whose path goes on with `name`.
    pub fn is_test_fixture(&self, file: &str, name: &str) -> bool {
        let file = to_posix(file);
        file.match_indices('/')
            .map(|(at, _)| file.split_at(at + 1))
            .any(|(folder, rest)| rest.starts_with(name) && self.asks().inputs.is_match(folder))
    }

    /// The source root that a longer path runs through.
    pub fn source_root_of(&self, file: &str) -> Option<&str> {
        self.source_roots
            .iter()
            .find(|root| !is_project_root(root) && file.contains(&format!("/{root}/")))
            .map(String::as_str)
    }

    fn source_path_under(&self, file: &str) -> Option<String> {
        let posix = to_posix(file);
        if let Some(root) = self.source_root_of(&posix) {
            return posix.find(&format!("/{root}/")).map(|at| posix[at + 1..].to_string());
        }
        let whole_project = self.source_roots.iter().any(|root| is_project_root(root));
        if !whole_project || !Path::new(file).is_absolute() {
            return None;
        }
        let file = lexical(Path::new(file));
        let relative = to_posix(file.strip_prefix(&self.asks().root).ok()?.to_str()?);
        (!relative.is_empty() && !relative.starts_with("..")).then(|| relative.into_owned())
    }

    /// The path from its source root on, for a path that starts somewhere else.
    pub fn source_path_of(&self, file: &str) -> Option<String> {
        let found = self.source_path_under(file)?;
        let whole_project = self.source_roots.iter().any(|root| is_project_root(root));
        let hidden = whole_project && (self.is_generated_path(&found) || self.is_excluded(&found));
        (!hidden).then_some(found)
    }

    pub fn is_end_to_end_test(&self, file: &str) -> bool {
        self.test_roots.iter().any(|root| root == END_TO_END_ROOT)
            && below_root(&to_posix(file), END_TO_END_ROOT).is_some()
    }
}
