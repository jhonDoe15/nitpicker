//! The files or globs a `package.json` names as what others import.
use super::Package;
use super::places::{excluded, extension, joined};
use crate::typescript::resolve::Json;
use crate::typescript::runner::Project;
use crate::typescript::sibling_files::text::Pattern;
use std::path::Path;

const ENTRY_FIELDS: [&str; 5] = ["source", "types", "typings", "module", "main"];
const FALLBACK_ROOTS: [&str; 2] = ["src", "."];
const EXTENSIONS: [&str; 8] = ["ts", "tsx", "mts", "cts", "js", "jsx", "mjs", "cjs"];

/// What an entry point of a package can be.
pub struct Sources {
    roots: Vec<String>,
    excluded: Vec<Pattern>,
}

fn collect(value: &Json, with_subpaths: bool, found: &mut Vec<String>) {
    let entry = value.get(".").filter(|_| !with_subpaths);
    match (value, entry) {
        (Json::Text(text), _) => found.push(text.clone()),
        (Json::List(items), _) => items.iter().for_each(|item| collect(item, with_subpaths, found)),
        (_, Some(Json::Text(text))) => found.push(text.clone()),
        (Json::Object(_), entry) => {
            let from = entry.unwrap_or(value);
            if let Json::List(items) = from {
                return items.iter().for_each(|item| collect(item, with_subpaths, found));
            }
            for key in from
                .keys()
                .into_iter()
                .filter(|key| with_subpaths || !key.starts_with('.'))
            {
                collect(from.get(key).unwrap_or(&Json::Null), with_subpaths, found);
            }
        }
        _ => {}
    }
}

/// The paths the manifest names, those of subpaths such as `./button` only when asked for.
fn targets(package: &Package, with_subpaths: bool) -> Vec<String> {
    let fields = ENTRY_FIELDS.iter().filter_map(|field| package.manifest.get(field));
    let mut found: Vec<String> = fields.filter_map(Json::text).map(String::from).collect();
    if let Some(exports) = package.manifest.get("exports") {
        collect(exports, with_subpaths, &mut found);
    }
    found.iter().map(|target| joined(&package.dir, target)).collect()
}

impl Sources {
    pub fn of(project: &Project) -> Result<Sources, String> {
        let fallback = FALLBACK_ROOTS.map(String::from);
        Ok(Sources {
            roots: project.layout.source_roots.iter().cloned().chain(fallback).collect(),
            excluded: excluded(project)?,
        })
    }

    fn has(&self, file: &str) -> bool {
        EXTENSIONS.contains(&extension(file))
            && !file.ends_with(".d.ts")
            && !self.excluded.iter().any(|glob| glob.is_match(file))
            && Path::new(file).exists()
    }

    fn indexes(&self, package: &Package) -> Vec<String> {
        let index = |root: &String| EXTENSIONS.map(|ending| joined(&package.dir, &format!("{root}/index.{ending}")));
        self.roots.iter().flat_map(index).collect()
    }

    /// The source file that stands for the whole package.
    fn main(&self, package: &Package) -> Option<String> {
        let declared = targets(package, false).into_iter();
        declared.chain(self.indexes(package)).find(|file| self.has(file))
    }

    /// The source files, or the globs of them, that the package lets others import.
    pub fn public(&self, package: &Package) -> Vec<String> {
        let mut found = targets(package, true);
        found.retain(|target| target.contains('*') || self.has(target));
        if found.is_empty() {
            found.extend(self.main(package));
        }
        found
    }

    /// Those of a package that names nothing itself.
    pub fn default(&self, package: &Package) -> Option<String> {
        self.indexes(package).into_iter().find(|file| self.has(file))
    }

    /// Whether a file or glob the package could let others import may be under `root`.
    pub fn may_reach(&self, package: &Package, root: &str) -> bool {
        let inside = format!("{}/", root.strip_suffix('/').unwrap_or(root));
        let reaches = |candidate: &String| {
            let literal = candidate
                .split(['\\', '*', '?', '{', '}', ','])
                .next()
                .unwrap_or(candidate);
            literal.starts_with(&inside) || inside.starts_with(literal)
        };
        targets(package, true).iter().chain(&self.indexes(package)).any(reaches)
    }

    /// What the name of each package stands for as `paths` of a compiler config, each pattern once.
    pub fn paths(&self, packages: &[Package]) -> Vec<(String, Vec<String>)> {
        let mut found: Vec<(String, Vec<String>)> = Vec::new();
        for package in packages {
            let named = self.main(package).map(|file| (package.name.clone(), vec![file]));
            let below = self.roots.iter().map(|root| joined(&package.dir, &format!("{root}/*")));
            let whole = (format!("{}/*", package.name), below.collect());
            for (pattern, targets) in named.into_iter().chain([whole]) {
                set(&mut found, pattern, targets);
            }
        }
        found
    }
}

/// Sets a key as JavaScript sets a property: one that is there keeps its place.
pub fn set<Value>(entries: &mut Vec<(String, Value)>, key: String, value: Value) {
    match entries.iter_mut().find(|(known, _)| *known == key) {
        Some(entry) => entry.1 = value,
        None => entries.push((key, value)),
    }
}
