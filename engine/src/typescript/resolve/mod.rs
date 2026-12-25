//! Module resolution as the TypeScript compiler does it for a bundler, the modules a file names, and a bounded walk
//! over the files reachable from one. Shared by every check that follows imports.
mod builtin;
mod compiler;
mod named;
pub(crate) mod side;

pub use builtin::is_builtin;
pub use side::{note_unread, side_parsed_in, take_unread, with_named_parsed, with_side_parsed};

use compiler::config::{self, Options};
use compiler::json::Json;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

const CONFIG_NAMES: [&str; 2] = ["tsconfig.json", "jsconfig.json"];

/// The modules Node.js builds in, as `builtinModules` lists them.
const BUILTINS: &str = "_http_agent _http_client _http_common _http_incoming _http_outgoing _http_server _stream_duplex \
_stream_passthrough _stream_readable _stream_transform _stream_wrap _stream_writable _tls_common \
_tls_wrap assert async_hooks buffer child_process cluster console constants crypto dgram \
diagnostics_channel dns domain events fs http http2 https inspector module net os path perf_hooks \
process punycode querystring readline repl stream string_decoder sys timers tls trace_events tty url \
util v8 vm wasi worker_threads zlib";

/// How modules resolve for the files under one `tsconfig.json` or `jsconfig.json`, and what resolved so far, by
/// folder and name.
struct Project {
    options: Options,
    answers: Mutex<HashMap<(PathBuf, String), Option<(PathBuf, bool)>>>,
}

pub struct Modules {
    nearest: Mutex<HashMap<PathBuf, Arc<Project>>>,
    sources: Mutex<HashMap<PathBuf, Option<Arc<Vec<String>>>>>,
}

/// The `paths` of a config that takes nothing from another file, as absolute paths in the order JavaScript gives the
/// keys, or `None` when the config may read otherwise than the compiler reads it.
pub fn mapped_paths(config: &Path) -> Option<Vec<(String, Vec<String>)>> {
    let options = config::configured(&compiler::paths::slashes(&config.to_string_lossy()));
    if options.unsure.is_some() {
        return None;
    }
    let Some(mapping) = options.paths else {
        return Some(Vec::new());
    };
    let base = options.base_url.or(options.paths_base_path)?;
    let absolute = |target: &str| compiler::paths::absolute(target, &base);
    let targets = |key: &str| match mapping.get(key) {
        Some(Json::List(items)) => items.iter().map(|item| item.text().map(absolute)).collect(),
        _ => None,
    };
    mapping
        .keys()
        .into_iter()
        .map(|key| Some((key.to_string(), targets(key)?)))
        .collect()
}

/// The configs a build may follow instead of the `tsconfig.json` beside them.
const BUILD_CONFIGS: [&str; 2] = ["tsconfig.app.json", "tsconfig.build.json"];

/// Whether the nearest `tsconfig.json` of a file, up to `root`, turns strict null checks on.
pub fn strict_null_checks(file: &Path, root: &Path) -> Option<bool> {
    let mut beside = Vec::new();
    let mut folders = file.ancestors().skip(1).take_while(|folder| folder.starts_with(root));
    let config = folders.find_map(|folder| {
        beside.extend(
            BUILD_CONFIGS
                .iter()
                .map(|name| folder.join(name))
                .filter(|config| config.exists()),
        );
        Some(folder.join(CONFIG_NAMES[0])).filter(|config| config.exists())
    })?;
    let said = |config: &Path| compiler::strictness::null_checks(&compiler::paths::slashes(&config.to_string_lossy()));
    let own = said(&config)?;
    beside
        .iter()
        .all(|one| said(one).is_none_or(|other| other == own))
        .then_some(own)
}

/// How far `Modules::reaches` follows imports.
#[derive(Clone, Copy)]
pub struct Limits {
    pub depth: usize,
    pub files: usize,
}

pub(in crate::typescript) fn pattern_matches(pattern: &str, specifier: &str) -> bool {
    match pattern.split_once('*') {
        None => specifier == pattern,
        Some(("", "")) => false,
        Some((prefix, suffix)) => {
            specifier.len() >= pattern.len() - 1 && specifier.starts_with(prefix) && specifier.ends_with(suffix)
        }
    }
}

fn is_word(character: char) -> bool {
    character.is_ascii_alphanumeric() || matches!(character, '_' | '.' | '-')
}

fn is_package_specifier(specifier: &str) -> bool {
    let unscoped = match specifier.strip_prefix('@') {
        Some(rest) => match rest.split_once('/') {
            Some((scope, name)) if !scope.is_empty() && scope.chars().all(is_word) => name,
            _ => return false,
        },
        None => specifier,
    };
    let name = unscoped.split('/').next().unwrap_or_default();
    let first = specifier.split('/').next().unwrap_or_default();
    let builtin = BUILTINS.split(' ').any(|builtin| builtin == first);
    !name.is_empty() && name.chars().all(is_word) && !specifier.starts_with("node:") && !builtin
}

pub fn is_declaration(file: &Path) -> bool {
    let name = file.to_string_lossy();
    [".d.ts", ".d.mts", ".d.cts"]
        .iter()
        .any(|ending| name.ends_with(ending))
}

fn is_installed(file: &Path) -> bool {
    file.components().any(|part| part.as_os_str() == "node_modules")
}

impl Project {
    /// The compiler's answer for `specifier` written in `containing`: the file, and whether it is an external library.
    fn resolved(&self, specifier: &str, containing: &Path) -> Option<(PathBuf, bool)> {
        let key = (containing.parent()?.to_path_buf(), specifier.to_string());
        if let Some(known) = self.answers.lock().expect("lock").get(&key) {
            return known.clone();
        }
        let found = compiler::resolve(specifier, &containing.to_string_lossy(), &self.options);
        let found = found.map(|(file, external)| (PathBuf::from(file), external));
        self.answers.lock().expect("lock").insert(key, found.clone());
        found
    }

    /// `resolveModuleSpecifier` decides from the written name whether it may name a project file at all.
    fn may_be_file(&self, specifier: &str) -> bool {
        let local = specifier.starts_with('.') || Path::new(specifier).is_absolute();
        local || self.options.base_url.is_some() || self.is_pattern(specifier)
    }

    fn is_pattern(&self, specifier: &str) -> bool {
        self.options
            .paths
            .as_ref()
            .is_some_and(|mapping| mapping.keys().iter().any(|pattern| pattern_matches(pattern, specifier)))
    }
}

impl Modules {
    /// The one instance of a run, so that every file shares what was resolved and read.
    pub fn shared() -> &'static Modules {
        static SHARED: OnceLock<Modules> = OnceLock::new();
        SHARED.get_or_init(|| Modules {
            nearest: Mutex::new(HashMap::new()),
            sources: Mutex::new(HashMap::new()),
        })
    }

    fn project(file: Option<&Path>) -> Arc<Project> {
        let options = file
            .map(|file| config::configured(&compiler::paths::slashes(&file.to_string_lossy())))
            .unwrap_or_default();
        Arc::new(Project {
            options,
            answers: Mutex::default(),
        })
    }

    /// The nearest project, unless its config may read otherwise than the compiler reads it: then the file being
    /// linted goes back to the JavaScript rules.
    fn usable(&self, directory: &Path) -> Option<Arc<Project>> {
        let project = self.nearest(directory);
        match &project.options.unsure {
            Some(config) => {
                note_unread(Path::new(config));
                None
            }
            None => Some(project),
        }
    }

    fn nearest(&self, directory: &Path) -> Arc<Project> {
        if let Some(known) = self.nearest.lock().expect("lock").get(directory) {
            return known.clone();
        }
        let found = match (
            CONFIG_NAMES
                .iter()
                .map(|name| directory.join(name))
                .find(|file| file.exists()),
            directory.parent(),
        ) {
            (Some(file), _) => Self::project(Some(&file)),
            (None, Some(parent)) => self.nearest(parent),
            (None, None) => Self::project(None),
        };
        self.nearest
            .lock()
            .expect("lock")
            .insert(directory.to_path_buf(), found.clone());
        found
    }

    /// The project file `specifier` stands for when written in `containing`: a file of the project, or the source of
    /// a package that lives in the same repository. Installed packages and declaration files of packages are none.
    pub fn followed(&self, specifier: &str, containing: &Path) -> Option<PathBuf> {
        if let Some(found) = self.project_file(specifier, containing) {
            return Some(found);
        }
        let project = self.usable(containing.parent()?)?;
        let local = specifier.starts_with('.') || Path::new(specifier).is_absolute();
        if local || project.is_pattern(specifier) || !is_package_specifier(specifier) {
            return None;
        }
        let (found, _) = project.resolved(specifier, containing)?;
        (!is_installed(&found) && !is_declaration(&found)).then_some(found)
    }

    /// Whether the compiler keeps an import of `file` that nothing uses. A config it may read otherwise says nothing.
    pub fn keeps_unused_imports(&self, file: &Path) -> bool {
        let project = file.parent().map(|directory| self.nearest(directory));
        project.is_some_and(|project| project.options.unsure.is_none() && project.options.keeps_unused_imports)
    }

    /// Whether `resolveModuleSpecifier` calls `specifier` a package whose source is not in this repository.
    pub fn names_library(&self, specifier: &str, containing: &Path) -> bool {
        let Some(project) = containing.parent().and_then(|directory| self.usable(directory)) else {
            return false;
        };
        let local = specifier.starts_with('.') || Path::new(specifier).is_absolute() || project.is_pattern(specifier);
        !local && is_package_specifier(specifier) && self.followed(specifier, containing).is_none()
    }

    /// What `resolveModuleSpecifier` calls a file: what the compiler resolves for a name that is relative, matches a
    /// `paths` pattern or may go through `baseUrl`, unless the compiler calls it an external library.
    pub fn project_file(&self, specifier: &str, containing: &Path) -> Option<PathBuf> {
        let project = self.usable(containing.parent()?)?;
        if !project.may_be_file(specifier) {
            return None;
        }
        project
            .resolved(specifier, containing)
            .filter(|(_, external)| !external)
            .map(|(file, _)| file)
    }

    /// Every module the file names, anywhere in it and in source order: imports, re-exports, `require` and `import()`.
    pub fn sources(&self, file: &Path) -> Arc<Vec<String>> {
        let known = self.sources.lock().expect("lock").get(file).cloned();
        let found = known.unwrap_or_else(|| {
            let found = named::scanned(file).map(Arc::new);
            self.sources
                .lock()
                .expect("lock")
                .insert(file.to_path_buf(), found.clone());
            found
        });
        if found.is_none() {
            note_unread(file);
        }
        found.unwrap_or_default()
    }

    /// Follows imports breadth first from `entry`, which names `first`, and says whether a file that `wanted` accepts
    /// comes up before the walk would pass a limit.
    pub fn reaches(&self, entry: &Path, first: &[String], limits: Limits, wanted: impl Fn(&Path) -> bool) -> bool {
        let mut queue = vec![(entry.to_path_buf(), 0usize)];
        let mut visited: HashSet<PathBuf> = HashSet::from([entry.to_path_buf()]);
        let mut index = 0;
        while index < queue.len() {
            let (file, depth) = queue[index].clone();
            index += 1;
            if depth > 0 && wanted(&file) {
                return true;
            }
            let named = if depth == 0 {
                Arc::new(first.to_vec())
            } else {
                self.sources(&file)
            };
            let mut fresh: Vec<PathBuf> = Vec::new();
            for target in named.iter().filter_map(|specifier| self.followed(specifier, &file)) {
                if !visited.contains(&target) && !fresh.contains(&target) {
                    fresh.push(target);
                }
            }
            let room = if depth < limits.depth {
                limits.files.saturating_sub(visited.len())
            } else {
                0
            };
            if fresh.len() > room {
                return false;
            }
            for target in fresh {
                visited.insert(target.clone());
                queue.push((target, depth + 1));
            }
        }
        false
    }
}
