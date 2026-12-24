use crate::typescript::calls::Request;
use crate::typescript::calls::scan::Scanned;
use crate::typescript::context::module::Export;
use crate::typescript::resolve::{Modules, is_builtin};
use serde_json::Value;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

#[derive(Clone)]
pub enum Target {
    Project(Vec<usize>),
    Library,
    Unknown,
}

pub struct Project<'p> {
    request: &'p Request<'p>,
    pub files: &'p [Scanned],
    pub at: HashMap<&'p str, usize>,
    targets: RefCell<HashMap<(usize, String), Target>>,
    exports: Vec<BTreeMap<String, (usize, String)>>,
    spaces: Vec<BTreeMap<String, Vec<usize>>>,
    /// The names the project's own manifests give, which a registry package of the same name does not stand for.
    own: HashSet<String>,
}

pub fn package_of(source: &str) -> String {
    let parts = if source.starts_with('@') { 2 } else { 1 };
    source.split('/').take(parts).collect::<Vec<_>>().join("/")
}

fn declares(manifest: &Path, name: &str) -> bool {
    let Ok(text) = std::fs::read_to_string(manifest) else { return false };
    let Ok(manifest) = serde_json::from_str::<Value>(&text) else { return false };
    ["dependencies", "devDependencies", "peerDependencies", "optionalDependencies"]
        .iter()
        .any(|kind| manifest[kind].get(name).is_some_and(|version| !local_version(version)))
}

/// Whether a dependency is another folder of the project, whose calls are not those of a library.
fn local_version(version: &Value) -> bool {
    let version = version.as_str().unwrap_or_default();
    ["workspace:", "file:", "link:", "portal:"].iter().any(|scheme| version.starts_with(scheme))
}

fn installed(source: &str, containing: &Path) -> bool {
    let name = package_of(source);
    let outside = |found: PathBuf| found.components().any(|part| part.as_os_str() == "node_modules");
    is_builtin(source)
        || containing.ancestors().skip(1).any(|folder| {
            folder.join("node_modules").join(&name).canonicalize().is_ok_and(outside) || declares(&folder.join("package.json"), &name)
        })
}

fn own_names(project: &Path, files: &[Scanned]) -> HashSet<String> {
    let folders: HashSet<&Path> = files.iter().flat_map(|file| Path::new(&file.file).ancestors().skip(1)).collect();
    let manifests = folders.into_iter().map(|folder| project.join(folder).join("package.json"));
    let named = manifests.filter_map(|manifest| {
        let manifest: Value = serde_json::from_str(&std::fs::read_to_string(manifest).ok()?).ok()?;
        manifest["name"].as_str().map(str::to_string)
    });
    named.collect()
}

fn implementations(path: &str) -> impl Iterator<Item = String> + '_ {
    let stem = [".d.ts", ".d.mts", ".d.cts"].iter().find_map(|ending| path.strip_suffix(ending));
    stem.into_iter().flat_map(|stem| ["js", "mjs", "cjs", "jsx"].iter().map(move |end| format!("{stem}.{end}")))
}

impl<'p> Project<'p> {
    pub fn new(request: &'p Request<'p>, files: &'p [Scanned]) -> Self {
        let mut project = Project {
            request,
            files,
            at: files.iter().enumerate().map(|(at, file)| (file.file.as_str(), at)).collect(),
            targets: RefCell::new(HashMap::new()),
            exports: vec![BTreeMap::new(); files.len()],
            spaces: vec![BTreeMap::new(); files.len()],
            own: own_names(request.project, files),
        };
        project.spread();
        project
    }

    fn resolve(&self, from: usize, source: &str) -> Target {
        let containing = self.request.project.join(&self.files[from].file);
        if let Some(found) = Modules::shared().followed(source, &containing) {
            let relative = found.strip_prefix(self.request.project).ok();
            let relative = relative.map(|path| path.to_string_lossy().replace('\\', "/")).unwrap_or_default();
            let listed = std::iter::once(relative.clone()).chain(implementations(&relative));
            let found: Vec<usize> = listed.filter_map(|path| self.at.get(path.as_str()).copied()).collect();
            return if found.is_empty() { Target::Unknown } else { Target::Project(found) };
        }
        let name = package_of(source);
        if let Some(package) = self.request.packages.iter().find(|package| package.name == name) {
            let entries: Vec<usize> =
                package.entries.iter().filter_map(|entry| self.at.get(entry.as_str()).copied()).collect();
            return if source == name && !entries.is_empty() { Target::Project(entries) } else { Target::Unknown };
        }
        let local = source.starts_with('.') || source.starts_with('/');
        if !local && !self.own.contains(&name) && installed(source, &containing) { Target::Library } else { Target::Unknown }
    }

    pub fn target(&self, from: usize, source: &str) -> Target {
        let key = (from, source.to_string());
        if let Some(known) = self.targets.borrow().get(&key) {
            return known.clone();
        }
        let found = self.resolve(from, source);
        self.targets.borrow_mut().insert(key, found.clone());
        found
    }

    fn spread(&mut self) {
        let mut named = Vec::new();
        let mut starred = Vec::new();
        for (at, file) in self.files.iter().enumerate() {
            for export in &file.exports {
                match export {
                    Export::Local { exported, local } => {
                        self.exports[at].entry(exported.clone()).or_insert_with(|| (at, local.clone()));
                    }
                    Export::From { exported, imported, source } => {
                        let Target::Project(targets) = self.target(at, source) else { continue };
                        match (exported, imported) {
                            (Some(exported), Some(imported)) => {
                                named.push((at, exported.clone(), imported.clone(), targets));
                            }
                            (Some(exported), None) => {
                                self.spaces[at].insert(exported.clone(), targets);
                            }
                            _ => starred.extend(targets.into_iter().map(|target| (at, target))),
                        }
                    }
                }
            }
        }
        let mut changed = true;
        while changed {
            changed = false;
            for (at, exported, imported, targets) in &named {
                if !self.exports[*at].contains_key(exported)
                    && let Some(found) = targets.iter().find_map(|target| self.exports[*target].get(imported))
                {
                    let found = found.clone();
                    self.exports[*at].insert(exported.clone(), found);
                    changed = true;
                }
                let space = targets.iter().find_map(|target| self.spaces[*target].get(imported)).cloned();
                if let Some(space) = space.filter(|_| !self.spaces[*at].contains_key(exported)) {
                    self.spaces[*at].insert(exported.clone(), space);
                    changed = true;
                }
            }
            for (at, target) in &starred {
                let found: Vec<(String, (usize, String))> = self.exports[*target]
                    .iter()
                    .filter(|(name, _)| *name != "default" && !self.exports[*at].contains_key(*name))
                    .map(|(name, origin)| (name.clone(), origin.clone()))
                    .collect();
                let spaces: Vec<(String, Vec<usize>)> = self.spaces[*target]
                    .iter()
                    .filter(|(name, _)| !self.spaces[*at].contains_key(*name))
                    .map(|(name, space)| (name.clone(), space.clone()))
                    .collect();
                changed |= !found.is_empty() || !spaces.is_empty();
                self.exports[*at].extend(found);
                self.spaces[*at].extend(spaces);
            }
        }
    }

    pub fn origin(&self, file: usize, name: &str) -> Option<&(usize, String)> {
        self.exports[file].get(name)
    }

    pub fn namespace(&self, file: usize, name: &str) -> Option<&Vec<usize>> {
        self.spaces[file].get(name)
    }

    pub fn function(&self, file: usize, name: &str) -> Option<(usize, usize)> {
        let (file, local) = self.origin(file, name)?;
        self.files[*file].top.get(local).map(|at| (*file, *at))
    }

    fn shown(&self, file: usize, seen: &mut HashSet<usize>, into: &mut Vec<(usize, usize)>) {
        if !seen.insert(file) {
            return;
        }
        for (file, local) in self.exports[file].values() {
            into.extend(self.files[*file].top.get(local).map(|at| (*file, *at)));
        }
        for target in self.spaces[file].values().flatten() {
            self.shown(*target, seen, into);
        }
    }

    pub fn all_shown(&self, file: usize) -> Vec<(usize, usize)> {
        let mut into = Vec::new();
        self.shown(file, &mut HashSet::new(), &mut into);
        into
    }

    pub fn under(&self, from: usize, pattern: &str) -> Vec<usize> {
        let prefix = pattern.split('*').next().unwrap_or_default();
        let folder = Path::new(&self.files[from].file).parent().unwrap_or(Path::new(""));
        let mut parts: Vec<&str> = folder.to_str().unwrap_or_default().split('/').filter(|p| !p.is_empty()).collect();
        for part in prefix.split('/') {
            match part {
                "." | "" => {}
                ".." => {
                    parts.pop();
                }
                other => parts.push(other),
            }
        }
        let start = parts.join("/");
        (0..self.files.len()).filter(|at| self.files[*at].file.starts_with(&start)).collect()
    }
}
