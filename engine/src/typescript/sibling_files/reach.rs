//! Which sibling files the package reaches, as `relevantSiblingFiles` decides it: string logic on module names,
//! not module resolution. A relative name leads to the package that owns the joined path; another name to the
//! package with the longest matching name, else to the owners of the first matching `paths` alias's targets,
//! else to the owner of the name under `baseUrl`. Re-exporting files carry reach on to their own packages.
use super::text::{dirname, replace_first_star, resolve};
use crate::typescript::import_scan::Scanned;
use std::collections::{HashMap, HashSet};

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

struct Owners {
    longest_first: Vec<String>,
}

impl Owners {
    fn new(directories: Vec<&str>) -> Owners {
        let mut unique: Vec<String> = Vec::new();
        for directory in directories {
            if !unique.iter().any(|known| known == directory) {
                unique.push(directory.to_string());
            }
        }
        unique.sort_by_key(|directory| std::cmp::Reverse(directory.encode_utf16().count()));
        Owners { longest_first: unique }
    }

    fn of(&self, absolute: &str) -> Option<&str> {
        self.longest_first
            .iter()
            .find(|directory| {
                absolute == directory.as_str()
                    || absolute
                        .strip_prefix(directory.as_str())
                        .is_some_and(|rest| rest.starts_with('/'))
            })
            .map(String::as_str)
    }
}

fn alias_targets(aliases: &[(String, Vec<String>)], specifier: &str) -> Option<Vec<String>> {
    let name: Vec<u16> = specifier.encode_utf16().collect();
    for (pattern, targets) in aliases {
        let mut pieces = pattern.split('*');
        let prefix: Vec<u16> = pieces.next().unwrap_or_default().encode_utf16().collect();
        let suffix: Vec<u16> = pieces.next().unwrap_or_default().encode_utf16().collect();
        let matches = if pattern.contains('*') {
            name.starts_with(&prefix) && name.ends_with(&suffix)
        } else {
            specifier == pattern
        };
        if matches {
            let end = name.len().saturating_sub(suffix.len());
            let middle: &[u16] = if prefix.len() < end {
                &name[prefix.len()..end]
            } else {
                &[]
            };
            let replaced = targets.iter().map(|target| {
                let target: Vec<u16> = target.encode_utf16().collect();
                String::from_utf16_lossy(&replace_first_star(&target, middle))
            });
            return Some(replaced.collect());
        }
    }
    None
}

struct Targets<'a> {
    resolution: &'a Resolution<'a>,
    owners: Owners,
    by_name: Vec<&'a Package>,
    known: HashMap<String, Vec<String>>,
}

impl<'a> Targets<'a> {
    fn new(resolution: &'a Resolution<'a>) -> Targets<'a> {
        let directories =
            std::iter::once(resolution.project_root).chain(resolution.packages.iter().map(|it| it.dir.as_str()));
        let mut by_name: Vec<&Package> = resolution.packages.iter().collect();
        by_name.sort_by_key(|package| std::cmp::Reverse(package.name.encode_utf16().count()));
        Targets {
            resolution,
            owners: Owners::new(directories.collect()),
            by_name,
            known: HashMap::new(),
        }
    }

    fn owner(&self, absolute: &str) -> Option<String> {
        self.owners.of(absolute).map(String::from)
    }

    fn uncached(&self, file: &str, specifier: &str) -> Vec<String> {
        if specifier.starts_with('.') {
            return self.owner(&resolve(dirname(file), specifier)).into_iter().collect();
        }
        let named = self.by_name.iter().find(|it| {
            specifier == it.name
                || specifier
                    .strip_prefix(it.name.as_str())
                    .is_some_and(|rest| rest.starts_with('/'))
        });
        if let Some(package) = named {
            return vec![package.dir.clone()];
        }
        let candidates = match alias_targets(self.resolution.aliases, specifier) {
            Some(aliased) => aliased,
            None => self
                .resolution
                .base_url
                .map(|base| resolve(base, specifier))
                .into_iter()
                .collect(),
        };
        candidates
            .iter()
            .filter_map(|candidate| self.owner(candidate))
            .collect()
    }

    fn of(&mut self, file: &str, specifier: &str) -> Vec<String> {
        let key = if specifier.starts_with('.') {
            format!("{}\0{specifier}", dirname(file))
        } else {
            specifier.to_string()
        };
        if let Some(found) = self.known.get(&key) {
            return found.clone();
        }
        let found = self.uncached(file, specifier);
        self.known.insert(key, found.clone());
        found
    }
}

fn is_within(directory: &str, root: &str) -> bool {
    directory == root || directory.strip_prefix(root).is_some_and(|rest| rest.starts_with('/'))
}

/// The files that import a reached package, in their given order.
pub fn relevant_files(resolution: &Resolution, files: &[String], scans: &HashMap<String, Scanned>) -> Vec<String> {
    let mut targets = Targets::new(resolution);
    let imported: Vec<HashSet<String>> = files
        .iter()
        .map(|file| {
            let names = scans.get(file).map(|scan| scan.imports.as_slice()).unwrap_or_default();
            names.iter().flat_map(|specifier| targets.of(file, specifier)).collect()
        })
        .collect();
    let directories =
        std::iter::once(resolution.project_root).chain(resolution.packages.iter().map(|it| it.dir.as_str()));
    let mut reached: HashSet<String> = directories
        .filter(|dir| is_within(dir, resolution.project_root))
        .map(String::from)
        .collect();
    let reexporting: Vec<(usize, String)> = files
        .iter()
        .enumerate()
        .filter(|(_, file)| scans.get(*file).is_some_and(|scan| scan.reexports))
        .filter_map(|(index, file)| targets.owner(file).map(|owner| (index, owner)))
        .collect();
    loop {
        let grown: Vec<&String> = reexporting
            .iter()
            .filter(|(index, owner)| {
                !reached.contains(owner) && imported[*index].iter().any(|dir| reached.contains(dir))
            })
            .map(|(_, owner)| owner)
            .collect();
        if grown.is_empty() {
            break;
        }
        let grown: Vec<String> = grown.into_iter().cloned().collect();
        reached.extend(grown);
    }
    let reaches = |index: usize| imported[index].iter().any(|dir| reached.contains(dir));
    files
        .iter()
        .enumerate()
        .filter(|(index, _)| reaches(*index))
        .map(|(_, file)| file.clone())
        .collect()
}
