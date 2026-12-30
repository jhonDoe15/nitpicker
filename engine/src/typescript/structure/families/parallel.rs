//! `parallel-modules`: three or more modules in different folders that repeat the same parts, renamed or reordered.
use super::bodies::{Bodies, Place};
use super::buckets::{Bucket, Group, MIN_CODE_PARTS, MIN_MODULES, MIN_PARTS, family_buckets};
use super::words::{member_keys, path_words};
use super::{Found, listed_up_to};
use crate::project::by_code_units;
use crate::project::facts::{Definition, Source};
use crate::project::identity::hash;
use rustc_hash::{FxHashMap, FxHashSet};

const RULE: &str = "parallel-modules";
const MIN_CODE_TOKENS: usize = 20;
/// Exports that a framework reads by their name.
const ROUTE_SETTINGS: [&str; 10] = [
    "dynamic",
    "dynamicParams",
    "revalidate",
    "fetchCache",
    "runtime",
    "preferredRegion",
    "maxDuration",
    "metadata",
    "viewport",
    "config",
];

/// Definitions of one name that are alike, and the modules they are in.
struct Cluster {
    key: String,
    members: Vec<Place>,
    modules: Vec<usize>,
}

/// Modules in the order of their paths, and the numbers of the clusters they all have a part in.
struct Family {
    modules: Vec<usize>,
    shared: Vec<usize>,
}

fn group_of(part: &Definition) -> Option<Group> {
    if part.entry || (part.is_exported() && ROUTE_SETTINGS.contains(&part.name.as_str())) {
        return None;
    }
    match &*part.kind {
        "function" | "class" => (part.tokens.len() >= MIN_CODE_TOKENS).then_some(Group::Code),
        "type" | "interface" | "enum" => Some(Group::Shape),
        "const" => Some(Group::Value),
        _ => None,
    }
}

fn folder_of(path: &str) -> &str {
    match path.rfind('/') {
        Some(0) => "/",
        Some(end) => &path[..end],
        None => ".",
    }
}

fn distinct<T: Copy + Eq + std::hash::Hash>(items: impl Iterator<Item = T>) -> Vec<T> {
    let mut seen = FxHashSet::default();
    items.filter(|item| seen.insert(*item)).collect()
}

struct Search<'m> {
    modules: Vec<&'m Source>,
    folders: Vec<&'m str>,
    clusters: Vec<Cluster>,
}

impl<'m> Search<'m> {
    fn part(&self, (module, part): Place) -> &'m Definition {
        &self.modules[module].definitions[part]
    }

    /// The definitions of `module` in the shared clusters, each once.
    fn parts_in(&self, module: usize, shared: &[usize]) -> Vec<Place> {
        let members = shared.iter().flat_map(|cluster| &self.clusters[*cluster].members);
        distinct(members.copied().filter(|place| place.0 == module))
    }

    fn is_family(&self, family: &Family) -> bool {
        let folders: FxHashSet<&str> = family.modules.iter().map(|module| self.folders[*module]).collect();
        let parts = self.parts_in(family.modules[0], &family.shared);
        let code = parts
            .iter()
            .filter(|place| matches!(&*self.part(**place).kind, "function" | "class"))
            .count();
        folders.len() == family.modules.len() && parts.len() >= MIN_PARTS && code >= MIN_CODE_PARTS
    }

    fn families(&self) -> Vec<Family> {
        let mut by_module: FxHashMap<usize, Vec<usize>> = FxHashMap::default();
        for (number, cluster) in self.clusters.iter().enumerate() {
            for module in &cluster.modules {
                by_module.entry(*module).or_default().push(number);
            }
        }
        let mut known = FxHashSet::default();
        let mut found = Vec::new();
        for cluster in &self.clusters {
            if !known.insert(&cluster.modules) {
                continue;
            }
            let has_all = |number: &usize| {
                let modules = &self.clusters[*number].modules;
                cluster
                    .modules
                    .iter()
                    .all(|module| modules.binary_search(module).is_ok())
            };
            let family = Family {
                modules: cluster.modules.clone(),
                shared: by_module[&cluster.modules[0]].iter().copied().filter(has_all).collect(),
            };
            if self.is_family(&family) {
                found.push(family);
            }
        }
        found
    }

    fn found(&self, module: usize, family: &Family) -> Found {
        let mut parts: Vec<&Definition> = self
            .parts_in(module, &family.shared)
            .into_iter()
            .map(|place| self.part(place))
            .collect();
        parts.sort_by_key(|part| part.line);
        let names: Vec<String> = distinct(parts.iter().map(|part| part.name.as_str()))
            .into_iter()
            .map(|name| format!("`{name}`"))
            .collect();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let others: Vec<&str> = family
            .modules
            .iter()
            .filter(|other| **other != module)
            .map(|other| self.modules[*other].path.as_str())
            .collect();
        let mut keys = distinct(family.shared.iter().map(|cluster| self.clusters[*cluster].key.as_str()));
        keys.sort_by(|left, right| by_code_units(left, right));
        Found {
            rule: RULE,
            path: self.modules[module].path.clone(),
            identity: format!("parallel-modules:{}", hash(&keys.join("\0"))),
            symbol: None,
            line: parts[0].line,
            message: format!(
                "This module repeats {} parts of {} ({}), with renamed names or reordered statements. \
                 Move the shared parts into one module that takes the parts that differ as parameters.",
                names.len(),
                listed_up_to(&others),
                listed_up_to(&names)
            ),
        }
    }
}

/// The members of a bucket in groups that are linked by likeness, each group in the order it was reached.
fn linked(bucket: &Bucket, folders: &[&str], bodies: &mut Bodies) -> Vec<Vec<Place>> {
    let members = &bucket.members;
    let mut seen = vec![false; members.len()];
    let mut groups = Vec::new();
    for start in 0..members.len() {
        if seen[start] {
            continue;
        }
        seen[start] = true;
        let mut reached = vec![members[start]];
        let mut next = 0;
        while let Some(member) = reached.get(next).copied() {
            next += 1;
            for (other, place) in members.iter().enumerate() {
                if seen[other] || folders[member.0] == folders[place.0] {
                    continue;
                }
                seen[other] = match bucket.group {
                    Group::Code => bodies.are_similar(member, *place),
                    Group::Shape | Group::Value => bodies.are_equal(member, *place),
                };
                if seen[other] {
                    reached.push(*place);
                }
            }
        }
        groups.push(reached);
    }
    groups
}

fn clusters_of(bucket: &Bucket, folders: &[&str], bodies: &mut Bodies) -> Vec<Cluster> {
    let groups = linked(bucket, folders, bodies).into_iter().map(|members| {
        let mut modules = distinct(members.iter().map(|place| place.0));
        modules.sort_unstable();
        Cluster {
            key: format!("[\"{}\",\"{}\"]", bucket.group.name(), bucket.key),
            members,
            modules,
        }
    });
    groups.filter(|cluster| cluster.modules.len() >= MIN_MODULES).collect()
}

/// The biggest family of each module: the one with the most modules, then with the most shared parts.
fn best_families(families: &[Family], modules: usize) -> Vec<Option<&Family>> {
    let mut best: Vec<Option<&Family>> = vec![None; modules];
    let size = |family: &Family| (family.modules.len(), family.shared.len());
    for family in families {
        for module in &family.modules {
            let current = &mut best[*module];
            if current.is_none_or(|current| size(family) > size(current)) {
                *current = Some(family);
            }
        }
    }
    best
}

pub fn findings(modules: &[Source]) -> Vec<Found> {
    let mut sorted: Vec<&Source> = modules.iter().collect();
    sorted.sort_by(|left, right| by_code_units(&left.path, &right.path));
    let words: Vec<Vec<String>> = sorted.iter().map(|module| path_words(&module.path)).collect();
    let mut named = Vec::new();
    for (number, module) in sorted.iter().enumerate() {
        for (place, part) in module.definitions.iter().enumerate() {
            let Some(group) = group_of(part) else { continue };
            let keys = member_keys(&part.name, &words[number]);
            named.extend(keys.into_iter().map(|key| ((group, key), (number, place))));
        }
    }
    let folders: Vec<&str> = sorted.iter().map(|module| folder_of(&module.path)).collect();
    let mut bodies = Bodies::new(&words, |(module, part)| &sorted[module].definitions[part]);
    let clusters = family_buckets(named, &folders)
        .iter()
        .flat_map(|bucket| clusters_of(bucket, &folders, &mut bodies))
        .collect();
    drop(bodies);
    let search = Search {
        modules: sorted,
        folders,
        clusters,
    };
    let families = search.families();
    best_families(&families, search.modules.len())
        .into_iter()
        .enumerate()
        .filter_map(|(module, family)| Some(search.found(module, family?)))
        .collect()
}
