mod catalogue;
pub mod java;
mod script;
mod sizes;

use super::facts::{Family, Stated};
use super::libraries::imports_of;
use crate::engine::finding::Finding;
use catalogue::{CATALOGUE, Entry, Library};
use serde_json::Value;
use std::collections::HashMap;
use std::path::Path;

pub use script::read;

pub const RULE: &str = "library-copy";

const DECLARED: &[&str] = &["dependencies", "peerDependencies", "optionalDependencies"];

#[derive(Debug)]
pub struct Copy {
    pub entry: usize,
    pub name: String,
    pub line: usize,
    pub column: usize,
}

fn imports(module: &str, family: Family, library: &Library) -> bool {
    let separator = if family == Family::Java { '.' } else { '/' };
    module == library.module || (library.function != "default" && imports_of(module, separator, &library.module))
}

fn source_set(file: &str) -> Option<&str> {
    let (before, _) = file.split_once("/java/")?;
    let (folder, set) = before.rsplit_once('/').unwrap_or(("", before));
    (folder == "src" || folder.ends_with("/src")).then_some(set)
}

fn within_reach(file: &str, user: &Stated) -> bool {
    let set = source_set(&user.file);
    user.family != Family::Java || set.is_none_or(|set| set == "main") || set == source_set(file)
}

fn lowest(alternative: &str) -> Option<[u32; 3]> {
    let written = alternative.trim();
    let written = written
        .strip_prefix(">=")
        .unwrap_or(written.trim_start_matches(['^', '~', '=', 'v']));
    let first = written.split_whitespace().next()?;
    let mut parts = first.split('.');
    let mut numbers = [parts.next()?.parse().ok()?, 0, 0];
    for number in &mut numbers[1..] {
        *number = match parts.next() {
            None | Some("x" | "X" | "*") => 0,
            Some(part) => part.parse().ok()?,
        };
    }
    parts.next().is_none().then_some(numbers)
}

fn version(written: &str) -> Option<[u32; 3]> {
    let alternatives: Option<Vec<[u32; 3]>> = written.split("||").map(lowest).collect();
    alternatives?.into_iter().min()
}

fn declares(manifest: &Value, library: &Library) -> bool {
    let module = library.module.as_str();
    let optional = manifest["peerDependenciesMeta"][module]["optional"] == true;
    let fields = DECLARED
        .iter()
        .filter(|field| !(optional && **field == "peerDependencies"));
    let written = fields.filter_map(|field| manifest[*field][module].as_str()).next();
    let since = library.since.as_deref().and_then(version);
    let recent = |written: &str| written.starts_with("catalog:") || version(written) >= since;
    written.is_some_and(recent)
}

fn entry(family: Family, copy: &Copy) -> &'static Entry {
    match family {
        Family::Java => &CATALOGUE.java[copy.entry],
        _ => &CATALOGUE.script[copy.entry],
    }
}

fn told(copy: &Copy, entry: &Entry, library: &Library, users: usize) -> String {
    let files = if users == 1 {
        "1 file of this package imports"
    } else {
        &format!("{users} files of this package import")
    };
    let call = match (library.function.as_str(), library.module.rsplit_once('.')) {
        ("default", _) => format!("the function of `{}`", library.module),
        (function, Some((_, class))) => format!("`{class}.{function}` of `{}`", library.module),
        (function, None) => format!("`{function}` of `{}`", library.module),
    };
    format!(
        "`{}` {}, as {call} does, and {files} that library. Call it instead.",
        copy.name, entry.does
    )
}

pub fn findings(project: &Path, files: &[Stated]) -> Vec<Finding> {
    let mut packages: HashMap<&str, Vec<&Stated>> = HashMap::new();
    for stated in files {
        packages.entry(stated.package.as_str()).or_default().push(stated);
    }
    let mut found = Vec::new();
    for (package, members) in packages {
        if members.iter().all(|stated| stated.copies.is_empty()) {
            continue;
        }
        let text = std::fs::read_to_string(project.join(package).join("package.json")).unwrap_or_default();
        let manifest: Value = serde_json::from_str(&text).unwrap_or_default();
        for stated in &members {
            for copy in &stated.copies {
                let entry = entry(stated.family, copy);
                let used = |library: &Library| {
                    let imported = |other: &&&Stated| {
                        other.family == stated.family
                            && within_reach(&stated.file, other)
                            && other
                                .libraries
                                .iter()
                                .any(|one| imports(&one.module, stated.family, library))
                    };
                    let here = imported(&stated);
                    (here, members.iter().filter(imported).count())
                };
                let offered = entry
                    .libraries
                    .iter()
                    .filter(|it| stated.family == Family::Java || declares(&manifest, it));
                let best = offered.map(|it| (used(it), it)).rev().max_by_key(|(used, _)| *used);
                let Some(((_, users), library)) = best.filter(|((_, users), _)| *users > 0) else {
                    continue;
                };
                let message = told(copy, entry, library, users);
                found.push(super::finding(
                    &stated.file,
                    (copy.line, copy.column),
                    RULE,
                    copy.name.clone(),
                    message,
                ));
            }
        }
    }
    found
}
