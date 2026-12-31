//! The identity a finding is matched by, with paths and names as the change moved them.
pub mod names;
pub mod specifiers;

use super::request::{Finding, Pairs, Request};
use crate::engine::collation::locale_compare;
use regex::Regex;
use std::borrow::Cow;
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

pub type Map = HashMap<String, String>;

#[derive(Default)]
pub struct Moves {
    pub files: Map,
    /// The renames in the order git listed them.
    pub ordered: Pairs,
    longest_first: Pairs,
    directories: Map,
    pub names: Map,
    bare: HashMap<String, (String, String)>,
    bare_names: Map,
    covered: HashSet<String>,
    file_packages: HashMap<String, Map>,
    folders: Map,
    head_places: HashSet<String>,
    stems: Map,
    package_names: Map,
}

/// `value` as git writes a path.
pub fn normalize(value: &str) -> Cow<'_, str> {
    static NOT_NORMALIZED: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"\\|//|(?:^|/)\.{1,2}(?:/|$)|^$").expect("pattern"));
    if !NOT_NORMALIZED.is_match(value) {
        return Cow::Borrowed(value);
    }
    let normal = specifiers::posix_normalize(&value.replace('\\', "/"));
    Cow::Owned(normal.strip_prefix("./").map(String::from).unwrap_or(normal))
}

fn owned(pairs: &Pairs) -> Map {
    pairs.iter().cloned().collect()
}

static MODULE_SUFFIX: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?s)^(.*)@(:[0-9A-Za-z_.-]+(?::[0-9A-Za-z_.-]+)*)$").expect("pattern"));

impl Moves {
    pub fn none() -> Moves {
        Moves::default()
    }

    pub fn of(request: &Request) -> Moves {
        let declared = request.declared.as_ref();
        let covered: HashSet<String> = declared.map(|d| d.covered.iter().cloned().collect()).unwrap_or_default();
        let package_dirs: HashSet<String> =
            declared.map(|d| d.package_dirs.iter().cloned().collect()).unwrap_or_default();
        let mut bare = names::bare_file_moves(&request.renames, &covered, &package_dirs);
        bare.extend(declared.iter().flat_map(|d| d.bare.iter().cloned()));
        let mut qualified = names::qualified_name_moves(&request.renames, &covered);
        qualified.extend(declared.iter().flat_map(|d| d.names.iter().cloned()));
        let mut longest_first = request.renames.clone();
        longest_first.sort_by_key(|(old, _)| std::cmp::Reverse(old.encode_utf16().count()));
        let mut head_places = HashSet::new();
        for finding in &request.head {
            head_places.insert(finding.path.clone());
            if let Some(found) = MODULE_SUFFIX.captures(&finding.identity) {
                head_places.insert(found[2].to_string());
            }
        }
        Moves {
            files: owned(&request.renames),
            ordered: request.renames.clone(),
            longest_first,
            directories: owned(&request.directories),
            names: qualified,
            bare_names: names::agreed_pairs(bare.values().cloned()),
            bare,
            covered,
            file_packages: declared
                .map(|d| d.file_packages.iter().map(|(file, map)| (file.clone(), owned(map))).collect())
                .unwrap_or_default(),
            folders: declared.map(|d| owned(&d.folders)).unwrap_or_default(),
            head_places,
            stems: specifiers::stem_moves(&request.renames),
            package_names: owned(&request.packages),
        }
    }

    pub fn unmoved_key(finding: &Finding) -> String {
        static NONE: LazyLock<Moves> = LazyLock::new(Moves::default);
        NONE.keyed(finding, true)
    }

    pub fn key(&self, finding: &Finding) -> String {
        self.keyed(finding, false)
    }

    fn keyed(&self, finding: &Finding, unmoved: bool) -> String {
        let normalized = normalize(&finding.path);
        let cycle = parse_cycle(&finding.identity);
        let symbol = finding.symbol.clone().unwrap_or_default();
        if unmoved && cycle.is_none() {
            let canonical = sorted_pair(normalized.into_owned(), finding.identity.clone());
            return key_text(finding, &symbol, canonical);
        }
        let moved = (self.files.get(normalized.as_ref()).cloned()).or_else(|| self.moved_folder(&normalized));
        let packages = self.packages_of(&normalized, moved.as_deref());
        let own = self.bare.get(normalized.as_ref());
        let canonical = match cycle {
            Some((members, suffix)) => self.remap_cycle(&members, &suffix),
            None => {
                let (path, identity) = self.moved_canonical(finding, &normalized, moved, &packages, own);
                sorted_pair(path, identity)
            }
        };
        let symbol = self.remap_names(&self.remap_paths(&symbol), &packages, own);
        key_text(finding, &symbol, canonical)
    }

    fn moved_canonical(
        &self,
        finding: &Finding,
        normalized: &str,
        moved: Option<String>,
        packages: &Map,
        own: Option<&(String, String)>,
    ) -> (String, String) {
        let package = self.remap_package_identity(&finding.identity, &finding.path);
        let identity = package.as_ref().map_or(finding.identity.as_str(), |(identity, _)| identity);
        let suffixed = self.remap_module_suffix(identity);
        let rooted = self.remap_root_prefix(&self.remap_paths(&suffixed));
        let named = self.remap_names(&rooted, packages, own);
        let identity = specifiers::canonical_specifiers(&named, normalized, &self.stems, moved.as_deref());
        let path = (package.and_then(|(_, path)| path))
            .or(moved)
            .unwrap_or_else(|| normalized.to_string());
        (path, identity)
    }

    fn packages_of(&self, normalized: &str, moved: Option<&str>) -> Map {
        if self.covered.contains(normalized) {
            self.file_packages.get(normalized).cloned().unwrap_or_default()
        } else {
            moved.map(|moved| names::package_moves(normalized, moved)).unwrap_or_default()
        }
    }

    fn remap_names(&self, text: &str, packages: &Map, own: Option<&(String, String)>) -> String {
        let dotted = names::remap_qualified(text, &self.names, packages);
        match own {
            Some((from, to)) if dotted == text => {
                names::remap_bare(text, &Map::from([(from.clone(), to.clone())]))
            }
            _ => dotted,
        }
    }

    fn remap_paths(&self, identity: &str) -> String {
        let mut remapped = identity.to_string();
        for (old, new) in &self.longest_first {
            if remapped.contains(old.as_str()) {
                remapped = remapped.replace(old, new);
            }
        }
        remapped
    }

    fn remap_root_prefix(&self, identity: &str) -> String {
        match identity.find('|') {
            Some(at) if at > 0 && !self.directories.is_empty() => {
                format!("{}{}", map_directory(&identity[..at], &self.directories), &identity[at..])
            }
            _ => identity.to_string(),
        }
    }

    fn moved_folder(&self, path: &str) -> Option<String> {
        if path.contains('.') || self.folders.is_empty() {
            return None;
        }
        let moved = self.unambiguous(path, map_folder(path, &self.folders));
        (moved != path).then_some(moved)
    }

    fn unambiguous(&self, original: &str, mapped: String) -> String {
        if mapped != original && self.head_places.contains(&mapped) && !self.head_places.contains(original) {
            mapped
        } else {
            original.to_string()
        }
    }

    fn remap_module_suffix(&self, identity: &str) -> String {
        let parts = (!self.folders.is_empty()).then(|| MODULE_SUFFIX.captures(identity)).flatten();
        let Some(parts) = parts else { return identity.to_string() };
        let (rest, project) = (&parts[1], &parts[2]);
        let folder = project[1..].replace(':', "/");
        let mapped = format!(":{}", map_folder(&folder, &self.folders).replace('/', ":"));
        format!("{rest}@{}", self.unambiguous(project, mapped))
    }

    fn remap_package_identity(&self, identity: &str, finding_path: &str) -> Option<(String, Option<String>)> {
        static EDGE: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"^package-edge:([^\n\r]+)->([^\n\r]+)$").expect("pattern"));
        static METRIC: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"^package:([^\n\r]+):([^:]+)$").expect("pattern"));
        if self.package_names.is_empty() {
            return None;
        }
        if let Some(edge) = EDGE.captures(identity) {
            let moved = |name: &str| self.package_names.get(name).cloned().unwrap_or_else(|| name.to_string());
            let (source, target) = (&edge[1], &edge[2]);
            let path = (finding_path == source).then(|| self.package_names.get(source).cloned()).flatten();
            return Some((format!("package-edge:{}->{}", moved(source), moved(target)), path));
        }
        let metric = METRIC.captures(identity)?;
        let moved = self.package_names.get(&metric[1])?;
        Some((format!("package:{moved}:{}", &metric[2]), None))
    }

    fn remap_cycle(&self, members: &[String], suffix: &str) -> (String, String) {
        let remapped: Vec<String> = (members.iter())
            .map(|member| {
                (self.files.get(member))
                    .or_else(|| self.package_names.get(member))
                    .or_else(|| self.bare_names.get(member))
                    .cloned()
                    .unwrap_or_else(|| names::remap_qualified(member, &self.names, &Map::new()))
            })
            .collect();
        let rotated = |at: usize| [&remapped[at..], &remapped[..at]].concat();
        let best = (1..remapped.len()).map(rotated).fold(rotated(0), |best, rotation| {
            if locale_compare(&rotation.join("\0"), &best.join("\0")) == Ordering::Less {
                rotation
            } else {
                best
            }
        });
        (best[0].clone(), format!("cycle:{}{suffix}", best.join(">")))
    }
}

fn map_directory(directory: &str, moves: &Map) -> String {
    let parts: Vec<&str> = if directory.is_empty() { Vec::new() } else { directory.split('/').collect() };
    let found = (0..=parts.len())
        .rev()
        .map(|length| parts[..length].join("/"))
        .find_map(|candidate| Some((moves.get(&candidate)?.clone(), candidate)));
    match found {
        None => directory.to_string(),
        Some((moved, candidate)) => {
            let rest = &directory[candidate.len()..];
            let rest = rest.strip_prefix('/').unwrap_or(rest);
            [moved.as_str(), rest]
                .into_iter()
                .filter(|part| !part.is_empty())
                .collect::<Vec<_>>()
                .join("/")
        }
    }
}

fn map_folder(directory: &str, folders: &Map) -> String {
    let parts: Vec<&str> = directory.split('/').collect();
    for length in (1..=parts.len()).rev() {
        if let Some(moved) = folders.get(&parts[..length].join("/")) {
            return std::iter::once(moved.as_str())
                .chain(parts[length..].iter().copied())
                .collect::<Vec<_>>()
                .join("/");
        }
    }
    directory.to_string()
}

fn parse_cycle(identity: &str) -> Option<(Vec<String>, String)> {
    let rest = identity.strip_prefix("cycle:")?;
    let (members, suffix) = rest.find('|').map_or((rest, ""), |at| rest.split_at(at));
    let ends_in_break = suffix.contains(['\n', '\r', '\u{2028}', '\u{2029}']);
    (!members.is_empty() && !ends_in_break)
        .then(|| (members.split('>').map(String::from).collect(), suffix.to_string()))
}

fn sorted_pair(path: String, identity: String) -> (String, String) {
    static PAIR: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^((?:[0-9A-Za-z_-]+:)*pair:)([^|]+)\|([^:]+)(:[^\n\r]*)?$").expect("pattern")
    });
    let Some(found) = PAIR.captures(&identity) else { return (path, identity) };
    let (first, second) = (&found[2], &found[3]);
    if locale_compare(first, second) != Ordering::Greater {
        return (path, identity);
    }
    let path = if path == first { second.to_string() } else { path };
    let suffix = found.get(4).map_or("", |suffix| suffix.as_str());
    let identity = format!("{}{second}|{first}{suffix}", &found[1]);
    (path, identity)
}

fn key_text(finding: &Finding, symbol: &str, (path, identity): (String, String)) -> String {
    let metric = finding.metric.as_ref().map_or("", |metric| metric.name.as_str());
    serde_json::to_string(&[
        finding.tool.as_str(),
        &finding.rule,
        &path,
        symbol,
        &identity,
        &finding.classification,
        metric,
    ])
    .expect("json")
}
