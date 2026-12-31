//! Where the imports of a file lead: the modules of the project it links to, and one text for what an imported name
//! means, so that two files that import the same thing under other paths say the same.
use crate::project::facts::{self, Name};
use crate::typescript::resolve::{Modules, Resolution};
use crate::typescript::structure::reuse::modules::{DEFAULT_EXPORT, Exports, Import};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

const WHOLE: &str = "*";

/// What a file says about other modules, before it is known where the names lead.
pub struct Written<'f> {
    pub imports: &'f [Import],
    pub dynamic: &'f [String],
    pub exports: &'f Exports,
}

/// What a module name leads to: a file of the project, or a package with its source when that is one.
pub enum Target {
    File(String),
    Package(Option<String>),
    Unknown,
}

impl Target {
    pub fn place(self) -> Option<String> {
        match self {
            Target::File(file) => Some(file),
            Target::Package(source) => source,
            Target::Unknown => None,
        }
    }
}

pub struct Links {
    root: PathBuf,
    /// The folders whose files are files of the project: its own, the real one behind it, and the checkout its
    /// installed packages are linked from.
    roots: Vec<String>,
    modules: &'static Modules,
}

fn slashed(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

fn linked(name: &str, alias: Option<&str>) -> Name {
    Name {
        name: name.to_string(),
        alias: alias.filter(|alias| *alias != name).map(String::from),
    }
}

fn records(written: &Written) -> Vec<(String, Vec<Name>, bool)> {
    let mut found = Vec::new();
    let mut bindings = HashMap::new();
    for import in written.imports {
        let default = import
            .default_name
            .iter()
            .map(|local| linked(DEFAULT_EXPORT, Some(local)));
        let whole = import.namespace_name.iter().map(|local| linked(WHOLE, Some(local)));
        let named = (import.named.iter()).map(|name| linked(&name.imported, Some(&name.local)));
        found.push((
            import.specifier.clone(),
            default.chain(whole).chain(named).collect(),
            false,
        ));
        bindings.extend((import.named.iter()).map(|name| (name.local.as_str(), (&import.specifier, &name.imported))));
    }
    for specifier in written.dynamic {
        found.push((specifier.clone(), vec![linked(WHOLE, None)], false));
    }
    for namespace in &written.exports.namespaces {
        found.push((
            namespace.specifier.clone(),
            vec![linked(WHOLE, Some(&namespace.name))],
            true,
        ));
    }
    for reexport in &written.exports.reexports {
        let named = (reexport.names.iter()).map(|name| linked(&name.imported, Some(&name.exported)));
        let names = if reexport.star {
            vec![linked(WHOLE, None)]
        } else {
            named.collect()
        };
        found.push((reexport.specifier.clone(), names, true));
    }
    for local in &written.exports.locals {
        if let Some((specifier, imported)) = bindings.get(local.local.as_str()) {
            found.push((
                (*specifier).clone(),
                vec![linked(imported, Some(&local.exported))],
                true,
            ));
        }
    }
    found
}

impl Links {
    pub fn of(root: &Path) -> std::io::Result<Links> {
        let installed = root.join("node_modules");
        let mut roots = vec![slashed(root), slashed(&std::fs::canonicalize(root)?)];
        if installed.exists() {
            roots.extend(std::fs::canonicalize(installed)?.parent().map(slashed));
        }
        Ok(Links {
            root: root.to_path_buf(),
            roots,
            modules: Modules::shared(),
        })
    }

    /// Where to read a file of the project.
    pub fn path(&self, file: &str) -> PathBuf {
        self.root.join(file)
    }

    fn placed(&self, file: &Path) -> Option<String> {
        let file = slashed(file);
        let below = |root: &String| file.strip_prefix(root.as_str())?.strip_prefix('/').map(String::from);
        self.roots.iter().find_map(below)
    }

    pub fn target(&self, specifier: &str, from: &str) -> Target {
        match self.modules.resolution(specifier, &self.path(from)) {
            Resolution::File(file) => self.placed(&file).map_or(Target::Unknown, Target::File),
            Resolution::Package(source) => Target::Package(source.and_then(|file| self.placed(&file))),
            Resolution::Unknown => Target::Unknown,
        }
    }

    /// One text for the module that `specifier` means in the file `from`.
    pub fn source(&self, specifier: &str, from: &str) -> String {
        let target = self.target(specifier, from);
        if let Target::File(file) = target {
            return format!("file:{file}");
        }
        if specifier.starts_with('.') {
            let folder = from.rsplit_once('/').map_or(".", |(folder, _)| folder);
            let path = crate::typescript::resolve::normalized(&format!("{folder}/{specifier}"));
            return format!("path:{path}");
        }
        let kind = if matches!(target, Target::Package(_)) {
            "package"
        } else {
            "ignored"
        };
        format!("{kind}:{specifier}")
    }

    /// What each name means that the file imports, by the name it has there.
    pub fn names(&self, imports: &[Import], from: &str) -> HashMap<String, String> {
        let mut found = HashMap::new();
        for import in imports {
            let source = self.source(&import.specifier, from);
            let default = import.default_name.iter().map(|local| (local, DEFAULT_EXPORT));
            let whole = import.namespace_name.iter().map(|local| (local, WHOLE));
            let named = import.named.iter().map(|name| (&name.local, name.imported.as_str()));
            let names = default.chain(whole).chain(named);
            found.extend(names.map(|(local, name)| (local.clone(), format!("{source}#{name}"))));
        }
        found
    }

    /// The imports, re-exports and dynamic loads of the file `from` that lead to files of the project.
    pub fn imports(&self, written: &Written, from: &str) -> Vec<facts::Import> {
        let found = records(written).into_iter().filter_map(|(specifier, names, reexport)| {
            Some(facts::Import {
                from: from.to_string(),
                to: self.target(&specifier, from).place()?,
                names,
                reexport,
                ..facts::Import::default()
            })
        });
        found.collect()
    }
}
