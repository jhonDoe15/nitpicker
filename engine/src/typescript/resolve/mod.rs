//! Module resolution as the TypeScript compiler does it for a bundler, the modules a file names, and a bounded walk
//! over the files reachable from one. Shared by every check that follows imports.
mod builtin;
mod compiler;
mod named;
mod settings;
pub(crate) mod side;

pub use builtin::is_builtin;
pub use side::{Side, note_unread, recorded, side_parsed_in, take_unread, with_named_parsed, with_side_parsed};

pub use compiler::circles::extends_in_a_circle;
use compiler::config::{self, Options};
pub use compiler::json::{Json, object as json_object};
pub use compiler::paths::normalize as normalized;
use rustc_hash::FxHashSet;
pub use settings::{mapped_paths, strict_null_checks};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex, OnceLock};

const CONFIG_NAMES: [&str; 2] = ["tsconfig.json", "jsconfig.json"];

/// The modules Node.js builds in, as `builtinModules` lists them.
const BUILTINS: &str = "_http_agent _http_client _http_common _http_incoming _http_outgoing _http_server \
_stream_duplex _stream_passthrough _stream_readable _stream_transform _stream_wrap _stream_writable _tls_common \
_tls_wrap assert async_hooks buffer child_process cluster console constants crypto dgram \
diagnostics_channel dns domain events fs http http2 https inspector module net os path perf_hooks \
process punycode querystring readline repl stream string_decoder sys timers tls trace_events tty url \
util v8 vm wasi worker_threads zlib";

static LISTED: LazyLock<FxHashSet<&str>> = LazyLock::new(|| BUILTINS.split(' ').collect());

/// How modules resolve for the files under one `tsconfig.json` or `jsconfig.json`, and what resolved so far, by
/// folder and name.
struct Project {
    options: Options,
    answers: Mutex<HashMap<(PathBuf, String), Option<(PathBuf, bool)>>>,
}

/// What a module name stands for, as `resolveModuleSpecifier` in `preset/modules/module-resolution.mts` says it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Resolution {
    File(PathBuf),
    /// A package, with its source when that is in this repository.
    Package(Option<PathBuf>),
    /// A module Node.js builds in, or a name that leads nowhere.
    Unknown,
}

pub struct Modules {
    nearest: Mutex<HashMap<PathBuf, Arc<Project>>>,
    sources: Mutex<HashMap<PathBuf, Option<Arc<Vec<String>>>>>,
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
    !name.is_empty() && name.chars().all(is_word) && !specifier.starts_with("node:") && !LISTED.contains(first)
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

/// The package a module name belongs to: its first part, or its first two under a scope.
pub fn package_name(specifier: &str) -> &str {
    let parts = if specifier.starts_with('@') { 2 } else { 1 };
    let end = specifier.match_indices('/').nth(parts - 1);
    &specifier[..end.map_or(specifier.len(), |(at, _)| at)]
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
        let options =
            file.map_or_default(|file| config::configured(&compiler::paths::slashes(&file.to_string_lossy())));
        Arc::new(Project {
            options,
            answers: Mutex::default(),
        })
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

    /// What `specifier` stands for when written in `containing`.
    pub fn resolution(&self, specifier: &str, containing: &Path) -> Resolution {
        let Some(directory) = containing.parent() else {
            return Resolution::Unknown;
        };
        let project = self.nearest(directory);
        let is_own = specifier.starts_with('.') || Path::new(specifier).is_absolute() || project.is_pattern(specifier);
        if is_own || project.options.base_url.is_some() {
            let found = project
                .resolved(specifier, containing)
                .filter(|(_, external)| !external);
            if let Some((file, _)) = found {
                return Resolution::File(file);
            }
        }
        if is_own || !is_package_specifier(specifier) {
            return Resolution::Unknown;
        }
        let source = project.resolved(specifier, containing).map(|(file, _)| file);
        Resolution::Package(source.filter(|file| !is_installed(file) && !is_declaration(file)))
    }

    /// The project file `specifier` stands for when written in `containing`: a file of the project, or the source of
    /// a package that lives in the same repository. Installed packages and declaration files of packages are none.
    pub fn followed(&self, specifier: &str, containing: &Path) -> Option<PathBuf> {
        match self.resolution(specifier, containing) {
            Resolution::File(file) => Some(file),
            Resolution::Package(source) => source,
            Resolution::Unknown => None,
        }
    }

    /// Whether the compiler keeps an import of `file` that nothing uses.
    pub fn keeps_unused_imports(&self, file: &Path) -> bool {
        let project = file.parent().map(|directory| self.nearest(directory));
        project.is_some_and(|project| project.options.keeps_unused_imports)
    }

    /// Whether `specifier` names a package whose source is not in this repository.
    pub fn names_library(&self, specifier: &str, containing: &Path) -> bool {
        matches!(self.resolution(specifier, containing), Resolution::Package(None))
    }

    /// The file a name that is relative, matches a `paths` pattern or goes through `baseUrl` stands for, unless the
    /// compiler calls it an external library.
    pub fn project_file(&self, specifier: &str, containing: &Path) -> Option<PathBuf> {
        match self.resolution(specifier, containing) {
            Resolution::File(file) => Some(file),
            _ => None,
        }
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
