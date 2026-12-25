//! Which files of the program a module name leads to, by the names of the files alone.
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

const EXTENSIONS: [&str; 8] = ["ts", "tsx", "mts", "cts", "js", "jsx", "mjs", "cjs"];

/// The `paths` of the config: the names by which files load a module of another package.
pub struct Modules {
    exact: HashMap<String, Vec<String>>,
    /// What comes before and after the `*` of a pattern, with its targets.
    patterns: Vec<(String, String, Vec<String>)>,
}

/// Where a module name leads.
pub enum Leads {
    /// One of these files, without their extension.
    To(Vec<String>),
    Unknown,
}

/// The path without its extension, and without a last `index`, so that a folder and its index are the same.
pub fn stem(path: &str) -> String {
    let bare = EXTENSIONS.iter().find_map(|extension| path.strip_suffix(extension)?.strip_suffix('.')).unwrap_or(path);
    bare.strip_suffix("/index").unwrap_or(bare).to_string()
}

fn joined(folder: &str, name: &str) -> String {
    let mut path = PathBuf::from(folder);
    for part in name.split('/') {
        match part {
            "" | "." => {}
            ".." => drop(path.pop()),
            part => path.push(part),
        }
    }
    path.to_string_lossy().into_owned()
}

/// Whether the path is a file, or names a module without its extension. A folder without an index can lead elsewhere.
fn is_there(stem: &str) -> bool {
    Path::new(stem).is_file()
        || EXTENSIONS
            .iter()
            .any(|end| ["", "/index"].iter().any(|index| Path::new(&format!("{stem}{index}.{end}")).is_file()))
}

impl Modules {
    pub fn of(paths: &serde_json::Value) -> Modules {
        let mut modules = Modules { exact: HashMap::new(), patterns: Vec::new() };
        for (path, targets) in paths.as_object().into_iter().flatten() {
            let targets = targets
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|target| target.as_str().map(String::from))
                .collect();
            match path.split_once('*') {
                Some((before, after)) => modules.patterns.push((before.to_string(), after.to_string(), targets)),
                None => drop(modules.exact.insert(path.clone(), targets)),
            }
        }
        modules
    }

    fn covering<'m, 'n>(&'m self, name: &'n str) -> impl Iterator<Item = (&'n str, &'m Vec<String>)> {
        self.patterns.iter().filter_map(move |(before, after, targets)| {
            Some((name.strip_prefix(before.as_str())?.strip_suffix(after.as_str())?, targets))
        })
    }

    /// Whether the name can lead to a file of the workspace: a relative or absolute path, a name of the package's own
    /// `imports`, or one that `paths` covers.
    pub fn may_be_workspace(&self, name: &str) -> bool {
        name.starts_with(['.', '/', '#'])
            || name.contains('\\')
            || self.exact.contains_key(name)
            || self.covering(name).next().is_some()
    }

    fn candidates(&self, folder: &str, name: &str) -> Vec<String> {
        if name.starts_with(['.', '/']) {
            return vec![if name.starts_with('/') { joined("/", name) } else { joined(folder, name) }];
        }
        let exact = self.exact.get(name).into_iter().flatten().cloned();
        exact
            .chain(
                self.covering(name)
                    .flat_map(|(middle, targets)| targets.iter().map(move |target| target.replacen('*', middle, 1))),
            )
            .collect()
    }
}

/// Follows the module names of files, and remembers which paths are on disk.
pub struct Follower<'m> {
    modules: &'m Modules,
    there: RefCell<HashMap<String, bool>>,
}

impl Follower<'_> {
    pub fn new(modules: &Modules) -> Follower<'_> {
        Follower { modules, there: RefCell::new(HashMap::new()) }
    }

    pub fn leads(&self, folder: &str, name: &str) -> Leads {
        let found: HashSet<String> = self.modules.candidates(folder, name).iter().map(|path| stem(path)).collect();
        let is_known = |path: &String| *self.there.borrow_mut().entry(path.clone()).or_insert_with(|| is_there(path));
        if found.iter().any(is_known) { Leads::To(found.into_iter().collect()) } else { Leads::Unknown }
    }

    /// The path a name that is not finished begins, or none when it can lead anywhere.
    pub fn begins(&self, folder: &str, name: &str) -> Option<String> {
        name.starts_with('.').then(|| joined(folder, name))
    }
}
