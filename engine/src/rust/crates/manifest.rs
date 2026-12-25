//! Packages as `Cargo.toml` describes them, read with the `toml` crate: the package's name, edition and
//! dependencies, its crate roots, and the workspace it belongs to (`[workspace] members` globs and `exclude`, the
//! `[workspace.package]` and `[workspace.dependencies]` its members inherit). Versions come from the `Cargo.lock`
//! of the workspace when it has one, else from the manifest's requirement.
use super::lock::Lock;
use super::modules::Crate;
use super::normal;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex};
use toml::{Table, Value};

pub(super) const MANIFEST: &str = "Cargo.toml";
const WORKSPACE: &str = "workspace";
pub(super) const PACKAGE: &str = "package";
const SOURCE: &str = "src";
const ASSUMED_EDITION: &str = "2021";
const PATH: &str = "path";
const ELSEWHERE: &[&str] = &[PATH, "git", "registry"];
/// The edition Cargo uses when a manifest names none.
const FIRST_EDITION: &str = "2015";
/// The dependency tables of a manifest, normal dependencies first so they win a name the others repeat.
const DEPENDENCY_TABLES: &[&str] = &["dependencies", "dev-dependencies", "build-dependencies"];
/// Folders whose `.rs` files (or `*/main.rs`) are crate roots of their own: binaries, tests, examples, benches.
const TARGET_FOLDERS: &[&str] = &["src/bin", "tests", "examples", "benches"];
const TARGET_TABLES: &[&str] = &["bin", "test", "example", "bench"];

/// One dependency as the package's code sees it.
pub struct Dependency {
    /// The package it names: the key, or `package = ".."` when the key renames it.
    pub package: String,
    /// The version `Cargo.lock` holds for the package, else the requirement the manifest writes.
    pub version: Option<String>,
    /// The version requirement the manifest writes, that of `[workspace.dependencies]` for `workspace = true`.
    pub requirement: Option<String>,
    /// Whether the package comes from a folder, a Git repository or another registry than crates.io.
    pub elsewhere: bool,
    /// The features the manifest enables, those of `[workspace.dependencies]` included for `workspace = true`.
    pub features: Vec<String>,
    /// Whether the package's default features are on, as they are unless the manifest says `default-features = false`.
    pub default_features: bool,
    /// The features that the package's own `[features]` can turn on: `sqlite` for `lite = ["sqlx/sqlite"]`.
    pub optional_features: Vec<String>,
    /// The folder of a `path` dependency, absolute: a crate of the same workspace, whose modules can be read.
    pub path: Option<PathBuf>,
}

pub struct Package {
    pub directory: PathBuf,
    pub name: String,
    /// The edition, `edition.workspace = true` followed; `2015` when the manifest names none, as for Cargo.
    pub edition: String,
    /// The root of the workspace the package is a member of.
    pub workspace: Option<PathBuf>,
    /// Keyed by the name code uses: the key of the manifest with `-` read as `_`.
    pub dependencies: HashMap<String, Dependency>,
    /// The crates of the package, the library first when there is one.
    pub crates: Vec<Crate>,
    pub library: bool,
    /// `publish = false` or `publish = []`, `publish.workspace = true` followed: no registry hands the package on.
    pub private: bool,
}

impl Package {
    /// The name paths into the package start with: the package name with `-` read as `_`.
    pub fn crate_name(&self) -> String {
        self.name.replace('-', "_")
    }

    /// The crate whose module tree holds the file, and the file's module path in it.
    pub fn home_of(&self, file: &Path) -> Option<(usize, Vec<String>)> {
        let mut holding = self
            .crates
            .iter()
            .enumerate()
            .filter(|(_, held)| held.root.parent().is_some_and(|folder| file.starts_with(folder)));
        holding.find_map(|(index, held)| held.locate(file).map(|module| (index, module)))
    }
}

static TOML: LazyLock<Mutex<HashMap<PathBuf, Option<Arc<Table>>>>> = LazyLock::new(Default::default);
static ASSUMED: LazyLock<Mutex<HashMap<PathBuf, Arc<Package>>>> = LazyLock::new(Default::default);
static PACKAGES: LazyLock<Mutex<HashMap<PathBuf, Option<Arc<Package>>>>> = LazyLock::new(Default::default);

/// A TOML file, parsed once per run; `None` when it is missing or does not parse.
pub(super) fn table(path: &Path) -> Option<Arc<Table>> {
    let mut known = TOML.lock().expect("toml cache");
    if let Some(found) = known.get(path) {
        return found.clone();
    }
    let read = std::fs::read_to_string(path)
        .ok()
        .and_then(|text| toml::from_str::<Table>(&text).ok())
        .map(Arc::new);
    known.insert(path.to_path_buf(), read.clone());
    read
}

/// The package that holds a source file: the nearest folder above it whose `Cargo.toml` has `[package]`.
pub fn of(file: &Path) -> Option<Arc<Package>> {
    let file = normal(file);
    nearest(file.parent())
}

/// The package whose folder is `directory`, or the nearest one above it.
pub fn at(directory: &Path) -> Option<Arc<Package>> {
    let directory = normal(directory);
    nearest(Some(&directory))
}

pub fn assumed(file: &Path) -> Option<Arc<Package>> {
    let source = file
        .ancestors()
        .skip(1)
        .find(|folder| folder.file_name().is_some_and(|name| name == SOURCE))?;
    let directory = source.parent()?;
    let mut known = ASSUMED.lock().expect("package cache");
    let package = known.entry(directory.to_path_buf()).or_insert_with(|| {
        let (roots, library) = roots(directory, &Table::new());
        Arc::new(Package {
            directory: directory.to_path_buf(),
            name: String::new(),
            edition: ASSUMED_EDITION.to_string(),
            workspace: None,
            dependencies: HashMap::new(),
            crates: roots.into_iter().map(Crate::new).collect(),
            library,
            private: false,
        })
    });
    Some(package.clone())
}

/// Climbs from a folder to the first `Cargo.toml`; a manifest without `[package]` (a virtual workspace) ends the
/// climb with no package. Every folder passed keeps the answer, so each package is read once.
fn nearest(start: Option<&Path>) -> Option<Arc<Package>> {
    let mut known = PACKAGES.lock().expect("package cache");
    let mut passed = Vec::new();
    let mut at = start;
    let found = loop {
        let Some(directory) = at else { break None };
        if let Some(hit) = known.get(directory) {
            break hit.clone();
        }
        passed.push(directory.to_path_buf());
        if let Some(manifest) = table(&directory.join(MANIFEST)) {
            break read(directory, &manifest).map(Arc::new);
        }
        at = directory.parent();
    };
    for directory in passed {
        known.insert(directory, found.clone());
    }
    found
}

/// The workspace a package is a member of: its root folder and root manifest.
struct Shared {
    root: PathBuf,
    manifest: Arc<Table>,
}

impl Shared {
    /// A table under `[workspace]`: `package` or `dependencies`.
    fn section(&self, key: &str) -> Option<&Table> {
        self.manifest.get(WORKSPACE)?.get(key)?.as_table()
    }
}

fn read(directory: &Path, manifest: &Table) -> Option<Package> {
    let package = manifest.get(PACKAGE)?.as_table()?;
    let name = package.get("name")?.as_str()?.to_string();
    let shared = workspace(directory, package);
    let edition = inherited(package.get("edition"), shared.as_ref(), "edition")
        .and_then(Value::as_str)
        .unwrap_or(FIRST_EDITION)
        .to_string();
    let publish = inherited(package.get("publish"), shared.as_ref(), "publish");
    let private =
        publish.is_some_and(|value| value.as_bool() == Some(false) || value.as_array().is_some_and(Vec::is_empty));
    let lock = Lock::of(shared.as_ref().map_or(directory, |found| found.root.as_path()));
    let dependencies = dependencies(directory, manifest, shared.as_ref(), &lock);
    let (roots, library) = roots(directory, manifest);
    let crates = roots.into_iter().map(Crate::new).collect();
    Some(Package {
        directory: directory.to_path_buf(),
        name,
        edition,
        workspace: shared.map(|found| found.root),
        dependencies,
        crates,
        library,
        private,
    })
}

/// A `[package]` field, or the `[workspace.package]` one when the field is `{ workspace = true }`.
fn inherited<'t>(written: Option<&'t Value>, shared: Option<&'t Shared>, key: &str) -> Option<&'t Value> {
    match written {
        Some(Value::Table(field)) if inherits(field) => shared?.section(PACKAGE)?.get(key),
        other => other,
    }
}

fn inherits(field: &Table) -> bool {
    field.get(WORKSPACE).and_then(Value::as_bool) == Some(true)
}

/// The workspace whose root lists the package: `package.workspace` when it names the root, else the first
/// folder at or above the package with a `[workspace]` table, as Cargo looks for it.
fn workspace(directory: &Path, package: &Table) -> Option<Shared> {
    let named = package
        .get(WORKSPACE)
        .and_then(Value::as_str)
        .map(|root| normal(&directory.join(root)));
    let candidates: Vec<PathBuf> = match named {
        Some(root) => vec![root],
        None => directory.ancestors().map(Path::to_path_buf).collect(),
    };
    for root in candidates {
        let Some(manifest) = table(&root.join(MANIFEST)) else {
            continue;
        };
        let Some(listed) = manifest.get(WORKSPACE).and_then(Value::as_table) else {
            continue;
        };
        let inside = member(&root, listed, directory);
        return inside.then_some(Shared { root, manifest });
    }
    None
}

/// Whether a `[workspace]` table at `root` takes in the package folder: the root itself, or a folder a `members`
/// glob matches that no `exclude` entry holds.
fn member(root: &Path, listed: &Table, directory: &Path) -> bool {
    if directory == root {
        return true;
    }
    let Ok(relative) = directory.strip_prefix(root) else {
        return false;
    };
    let relative = relative.to_string_lossy().replace('\\', "/");
    let entries = |key: &str| -> Vec<String> {
        let written = listed
            .get(key)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str);
        written
            .map(|entry| entry.trim_start_matches("./").trim_end_matches('/').to_string())
            .collect()
    };
    let excluded = entries("exclude")
        .iter()
        .any(|entry| relative == *entry || relative.starts_with(&format!("{entry}/")));
    !excluded && entries("members").iter().any(|pattern| glob(pattern, &relative))
}

/// Whether a `members` glob matches a relative folder, part by part: `*` and `?` stay inside one folder name.
fn glob(pattern: &str, relative: &str) -> bool {
    let patterns: Vec<&str> = pattern.split('/').collect();
    let parts: Vec<&str> = relative.split('/').collect();
    patterns.len() == parts.len()
        && patterns
            .iter()
            .zip(&parts)
            .all(|(pattern, part)| wild(pattern.as_bytes(), part.as_bytes()))
}

fn wild(pattern: &[u8], text: &[u8]) -> bool {
    match (pattern.split_first(), text.split_first()) {
        (None, None) => true,
        (Some((b'*', rest)), _) => wild(rest, text) || text.split_first().is_some_and(|(_, tail)| wild(pattern, tail)),
        (Some((b'?', rest)), Some((_, tail))) => wild(rest, tail),
        (Some((letter, rest)), Some((other, tail))) => letter == other && wild(rest, tail),
        _ => false,
    }
}

/// Every dependency of the manifest, those under `[target.'cfg(..)'.*]` included.
fn dependencies(
    directory: &Path,
    manifest: &Table,
    shared: Option<&Shared>,
    lock: &Lock,
) -> HashMap<String, Dependency> {
    let mut found = HashMap::new();
    let targets = manifest
        .get("target")
        .and_then(Value::as_table)
        .into_iter()
        .flat_map(|targets| targets.values())
        .filter_map(Value::as_table);
    for holder in std::iter::once(manifest).chain(targets) {
        for key in DEPENDENCY_TABLES {
            for (name, written) in holder.get(*key).and_then(Value::as_table).into_iter().flatten() {
                let mut read = dependency(name, written, directory, shared, lock);
                read.optional_features = passed_on(manifest, name);
                found.entry(name.replace('-', "_")).or_insert(read);
            }
        }
    }
    found
}

fn dependency(name: &str, written: &Value, directory: &Path, shared: Option<&Shared>, lock: &Lock) -> Dependency {
    let from_workspace = written.as_table().is_some_and(inherits);
    let (base, base_directory) = match shared.filter(|_| from_workspace) {
        Some(found) => (
            found.section("dependencies").and_then(|listed| listed.get(name)),
            found.root.as_path(),
        ),
        None => (Some(written), directory),
    };
    let field = |key: &str| base.and_then(|table| table.get(key)).and_then(Value::as_str);
    let package = field(PACKAGE).unwrap_or(name).to_string();
    let requirement = base.and_then(Value::as_str).or_else(|| field("version"));
    let mut features = strings(base, "features");
    if from_workspace {
        features.extend(strings(Some(written), "features"));
    }
    let kept = |table: &Value| {
        ["default-features", "default_features"]
            .iter()
            .find_map(|key| table.get(*key)?.as_bool())
    };
    let default_features = base.and_then(kept).or_else(|| kept(written)).unwrap_or(true);
    let requirement = requirement.map(str::to_string);
    let version = lock
        .version(&package, requirement.as_deref())
        .or_else(|| requirement.clone());
    let elsewhere = ELSEWHERE.iter().any(|key| field(key).is_some());
    let path = field(PATH).map(|folder| normal(&base_directory.join(folder)));
    Dependency {
        package,
        version,
        requirement,
        elsewhere,
        features,
        default_features,
        optional_features: Vec::new(),
        path,
    }
}

/// The features of a dependency that the package's own `[features]` name: `name/feature` or `name?/feature`.
fn passed_on(manifest: &Table, dependency: &str) -> Vec<String> {
    let groups = manifest
        .get("features")
        .and_then(Value::as_table)
        .into_iter()
        .flat_map(|features| features.values());
    let entries = groups.filter_map(Value::as_array).flatten().filter_map(Value::as_str);
    let named = entries.filter_map(|entry| entry.split_once('/'));
    let named = named.filter(|(name, _)| name.trim_end_matches('?') == dependency);
    named.map(|(_, feature)| feature.to_string()).collect()
}

fn strings(table: Option<&Value>, key: &str) -> Vec<String> {
    let listed = table.and_then(|table| table.get(key)).and_then(Value::as_array);
    listed
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect()
}

/// Whether a file is built for `cargo test` alone: it is under `tests/` or a `[[test]]` target, and the package makes
/// no library, binary, example or bench of it.
pub fn for_tests(package: &Package, file: &Path) -> bool {
    let manifest = table(&package.directory.join(MANIFEST)).unwrap_or_default();
    let is_file = |target: &Value| {
        target
            .get(PATH)
            .and_then(Value::as_str)
            .is_some_and(|path| normal(&package.directory.join(path)) == file)
    };
    let listed = |key: &str| {
        manifest
            .get(key)
            .and_then(Value::as_array)
            .is_some_and(|targets| targets.iter().any(is_file))
    };
    let within = |folder: &str| file.starts_with(package.directory.join(folder));
    let shipped = ["src/lib.rs", "src/main.rs", "src/bin", "examples", "benches"]
        .into_iter()
        .any(within);
    let shipped =
        shipped || ["bin", "example", "bench"].into_iter().any(listed) || manifest.get("lib").is_some_and(is_file);
    !shipped && (within("tests") || listed("test"))
}

/// The crate roots of a package that exist: `[lib] path` or `src/lib.rs` first, then the binaries, tests,
/// examples and benches the manifest lists or the folders hold, `src/main.rs` and `build.rs`. The flag says
/// whether the first is a library.
fn roots(directory: &Path, manifest: &Table) -> (Vec<PathBuf>, bool) {
    let written = |target: &Value| {
        target
            .get(PATH)
            .and_then(Value::as_str)
            .map(|path| directory.join(path))
    };
    let library = manifest
        .get("lib")
        .and_then(written)
        .or_else(|| Some(directory.join("src/lib.rs")))
        .filter(|path| path.is_file());
    let mut found: Vec<PathBuf> = library.iter().cloned().collect();
    for key in TARGET_TABLES {
        found.extend(
            manifest
                .get(*key)
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(written),
        );
    }
    found.push(directory.join("src/main.rs"));
    found.push(directory.join("build.rs"));
    for folder in TARGET_FOLDERS {
        let mut entries: Vec<PathBuf> = std::fs::read_dir(directory.join(folder))
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.path())
            .collect();
        entries.sort();
        found.extend(
            entries
                .into_iter()
                .map(|entry| if entry.is_dir() { entry.join("main.rs") } else { entry }),
        );
    }
    let mut seen = HashSet::new();
    found.retain(|path| {
        path.extension().and_then(|extension| extension.to_str()) == Some("rs")
            && path.is_file()
            && seen.insert(normal(path))
    });
    (found.iter().map(|path| normal(path)).collect(), library.is_some())
}
