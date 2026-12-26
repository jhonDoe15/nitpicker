//! Which sibling files the package reaches, as `relevantSiblingFiles` decides it: string logic on module names,
//! not module resolution. A relative name leads to the package that owns the joined path; another name to the
//! package with the longest matching name, else to the owners of the first matching `paths` alias's targets,
//! else to the owner of the name under `baseUrl`. Re-exporting files carry reach on to their own packages.
use super::text::{dirname, replace_first_star, resolve};
use crate::typescript::import_scan::Scanned;
use rustc_hash::FxHashMap;
use std::sync::Arc;

pub struct Package {
    pub dir: String,
    pub name: String,
}

pub struct Resolution<'a> {
    pub project_root: &'a str,
    pub packages: &'a [Package],
    pub aliases: &'a [(String, Vec<String>)],
    pub base_url: Option<&'a str>,
}

/// The directory among `known` that owns the path: the closest one that is the path or holds it.
fn closest<T: Copy>(known: &FxHashMap<&str, T>, path: &str) -> Option<T> {
    let mut rest = path;
    loop {
        if let Some(found) = known.get(rest) {
            return Some(*found);
        }
        rest = &rest[..rest.rfind('/')?];
    }
}

struct Alias<'a> {
    pattern: &'a str,
    prefix: &'a str,
    suffix: &'a str,
    targets: &'a [String],
}

impl<'a> Alias<'a> {
    fn new((pattern, targets): &'a (String, Vec<String>)) -> Alias<'a> {
        let mut pieces = pattern.split('*');
        Alias {
            pattern,
            prefix: pieces.next().unwrap_or_default(),
            suffix: pieces.next().unwrap_or_default(),
            targets,
        }
    }

    fn matches(&self, specifier: &str) -> bool {
        if self.pattern.len() == self.prefix.len() {
            return specifier == self.pattern;
        }
        specifier.starts_with(self.prefix) && specifier.ends_with(self.suffix)
    }

    fn targets_of(&self, specifier: &str) -> Vec<String> {
        let end = specifier.len().saturating_sub(self.suffix.len());
        let middle = specifier.get(self.prefix.len()..end).unwrap_or_default();
        let middle: Vec<u16> = middle.encode_utf16().collect();
        let replaced = self.targets.iter().map(|target| {
            let target: Vec<u16> = target.encode_utf16().collect();
            String::from_utf16_lossy(&replace_first_star(&target, &middle))
        });
        replaced.collect()
    }
}

/// A package directory, or the project root, by its place among the directories the scan knows.
type Directory = usize;

struct Targets<'a> {
    directories: FxHashMap<&'a str, Directory>,
    by_name: FxHashMap<&'a str, Directory>,
    aliases: Vec<Alias<'a>>,
    base_url: Option<&'a str>,
    /// What the names that are not relative lead to: the same from every file.
    known: FxHashMap<&'a str, Vec<Directory>>,
}

impl<'a> Targets<'a> {
    fn new(resolution: &Resolution<'a>) -> Targets<'a> {
        let mut directories = FxHashMap::from_iter([(resolution.project_root, 0)]);
        let mut by_name = FxHashMap::default();
        for package in resolution.packages {
            let next = directories.len();
            let directory = *directories.entry(package.dir.as_str()).or_insert(next);
            by_name.entry(package.name.as_str()).or_insert(directory);
        }
        Targets {
            directories,
            by_name,
            aliases: resolution.aliases.iter().map(Alias::new).collect(),
            base_url: resolution.base_url,
            known: FxHashMap::default(),
        }
    }

    fn owner(&self, absolute: &str) -> Option<Directory> {
        closest(&self.directories, absolute)
    }

    fn named(&self, specifier: &str) -> Vec<Directory> {
        if let Some(directory) = closest(&self.by_name, specifier) {
            return vec![directory];
        }
        let candidates = match self.aliases.iter().find(|alias| alias.matches(specifier)) {
            Some(alias) => alias.targets_of(specifier),
            None => self.base_url.map(|base| resolve(base, specifier)).into_iter().collect(),
        };
        candidates
            .iter()
            .filter_map(|candidate| self.owner(candidate))
            .collect()
    }

    /// The directories the names a file imports lead to, each once.
    fn of(&mut self, file: &str, imports: &'a [String]) -> Vec<Directory> {
        let mut found = Vec::new();
        for specifier in imports {
            if specifier.starts_with('.') {
                found.extend(self.owner(&resolve(dirname(file), specifier)));
                continue;
            }
            if !self.known.contains_key(specifier.as_str()) {
                let named = self.named(specifier);
                self.known.insert(specifier, named);
            }
            found.extend_from_slice(&self.known[specifier.as_str()]);
        }
        found.sort_unstable();
        found.dedup();
        found
    }
}

fn is_within(directory: &str, root: &str) -> bool {
    directory == root || directory.strip_prefix(root).is_some_and(|rest| rest.starts_with('/'))
}

/// The files that import a reached package, in their given order. `scans` holds each file's scan, if it has one.
pub fn relevant_files(resolution: &Resolution, files: &[String], scans: &[Option<Arc<Scanned>>]) -> Vec<String> {
    let mut targets = Targets::new(resolution);
    let imported: Vec<Vec<Directory>> = files
        .iter()
        .zip(scans)
        .map(|(file, scan)| {
            scan.as_ref()
                .map_or_default(|scan| targets.of(file, scan.imports.as_slice()))
        })
        .collect();
    let mut reached = vec![false; targets.directories.len()];
    for (path, directory) in &targets.directories {
        reached[*directory] = is_within(path, resolution.project_root);
    }
    let imports_any = |index: usize, among: &[bool]| imported[index].iter().any(|directory| among[*directory]);
    let reexporting: Vec<(usize, Directory)> = files
        .iter()
        .zip(scans)
        .enumerate()
        .filter(|(_, (_, scan))| scan.as_ref().is_some_and(|scan| scan.reexports))
        .filter_map(|(index, (file, _))| targets.owner(file).map(|owner| (index, owner)))
        .collect();
    loop {
        let grown: Vec<Directory> = reexporting
            .iter()
            .filter(|(index, owner)| !reached[*owner] && imports_any(*index, &reached))
            .map(|(_, owner)| *owner)
            .collect();
        if grown.is_empty() {
            break;
        }
        for owner in grown {
            reached[owner] = true;
        }
    }
    files
        .iter()
        .enumerate()
        .filter(|(index, _)| imports_any(*index, &reached))
        .map(|(_, file)| file.clone())
        .collect()
}
