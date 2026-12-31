//! Which files count as production code of another package of the repository.
use crate::typescript::knip::files::paths::posix_relative;
use crate::typescript::resolve::Modules;
use crate::typescript::runner::layout::Layout;
use crate::typescript::runner::layout::roots::{PROJECT_ROOT, to_posix};
use regex::Regex;
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

const MANIFEST: &str = "package.json";

static CODE_FILE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\.[cm]?[jt]sx?$").expect("a pattern"));
static DECLARATION: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\.d\.[cm]?ts$").expect("a pattern"));

/// What is no production code in a file of the graph that lies outside the project.
static TEST_FOLDER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?:^|/)(?:test|tests|__tests__|__mocks__|mocks|testing|testdata|e2e|fixtures|__fixtures__|",
        r"test-support|test-utils|scripts)/"
    ))
    .expect("a pattern")
});
static TEST_NAME: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\.(?:test|spec|e2e-spec|stories|story|config)\.[^/]+$|(?:^|/)\.[^/]*rc\.[^/]+$").expect("a pattern")
});

/// What is no production code in a package that a test names.
static TEST_SUPPORT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?:^|/)(?:__tests__|__mocks__|mocks|testing|test-support|test-utils|test-helpers|e2e|scripts)/|",
        r"\.(?:test|spec|e2e-spec|stories|story|config)\.[^/]+$|(?:^|/)\.[^/]*rc\.[^/]+$"
    ))
    .expect("a pattern")
});

fn is_own_code(file: &str) -> bool {
    CODE_FILE.is_match(file) && !DECLARATION.is_match(file) && !file.split('/').any(|part| part == "node_modules")
}

/// The way from a folder to a file, with `/` whatever the system.
pub fn way_to(folder: &Path, file: &Path) -> String {
    let slashed = |path: &Path| to_posix(&path.to_string_lossy()).into_owned();
    posix_relative(&slashed(folder), &slashed(file))
}

/// The files of the graph outside the project that are source code of the repository.
pub struct Siblings<'p> {
    project: &'p Path,
    real: PathBuf,
}

impl<'p> Siblings<'p> {
    pub fn new(project: &'p Path) -> Siblings<'p> {
        Siblings {
            project,
            real: project.canonicalize().unwrap_or_else(|_| project.to_path_buf()),
        }
    }

    pub fn is_source(&self, file: &str) -> bool {
        let Ok(real) = self.project.join(file).canonicalize() else {
            return false;
        };
        let path = way_to(&self.real, &real);
        path.starts_with("../")
            && is_own_code(&path)
            && !TEST_FOLDER.is_match(path.trim_start_matches("../"))
            && !TEST_NAME.is_match(&path)
    }
}

/// The production files that names of packages lead to, each name looked up once for a folder.
pub struct Packages<'p> {
    layout: &'p Layout,
    known: RefCell<HashMap<(PathBuf, String), Option<PathBuf>>>,
    source_roots: RefCell<HashMap<PathBuf, Vec<String>>>,
}

impl<'p> Packages<'p> {
    pub fn new(layout: &'p Layout) -> Packages<'p> {
        Packages {
            layout,
            known: RefCell::default(),
            source_roots: RefCell::default(),
        }
    }

    /// Whether the package has source roots of the layout and the file is in none of them.
    fn is_outside_source_roots(&self, root: &Path, file: &str) -> bool {
        let mut known = self.source_roots.borrow_mut();
        let present = known.entry(root.to_path_buf()).or_insert_with(|| {
            let roots = self.layout.source_roots.iter();
            roots
                .filter(|source| *source != PROJECT_ROOT && !source.starts_with("..") && root.join(source).exists())
                .cloned()
                .collect()
        });
        let holds = |source: &String| {
            file.strip_prefix(source.as_str())
                .is_some_and(|rest| rest.starts_with('/'))
        };
        !present.is_empty() && !present.iter().any(holds)
    }

    fn is_test_part(&self, file: &str) -> bool {
        let top = file.split('/').next().unwrap_or_default();
        self.layout.test_roots.iter().any(|root| root == top)
            || TEST_SUPPORT.is_match(file)
            || self.layout.is_test_file(file)
            || self.layout.is_fixture_path(file)
            || self.layout.is_generated_path(file)
    }

    fn is_production(&self, file: &Path) -> bool {
        if !is_own_code(&to_posix(&file.to_string_lossy())) {
            return false;
        }
        let Some(root) = file.ancestors().skip(1).find(|folder| folder.join(MANIFEST).exists()) else {
            return false;
        };
        let folder = root.file_name().unwrap_or_default().to_string_lossy();
        let is_test_support = TEST_SUPPORT.is_match(&format!("{folder}/"))
            || self.layout.test_roots.iter().any(|test_root| *test_root == folder);
        let within = way_to(root, file);
        !(is_test_support || self.is_outside_source_roots(root, &within) || self.is_test_part(&within))
    }

    /// The production file of the package that `specifier` names in the file `importer`.
    pub fn production_file(&self, specifier: &str, importer: &Path) -> Option<PathBuf> {
        let folder = importer.parent()?.to_path_buf();
        let mut known = self.known.borrow_mut();
        known
            .entry((folder, specifier.to_string()))
            .or_insert_with(|| {
                Modules::shared()
                    .followed(specifier, importer)
                    .filter(|file| self.is_production(file))
            })
            .clone()
    }
}
