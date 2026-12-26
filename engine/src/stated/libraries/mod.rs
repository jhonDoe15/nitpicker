mod table;

use super::facts::{Family, Import, Stated};
use crate::engine::finding::Finding;
use std::collections::{BTreeMap, BTreeSet};
pub use table::imports_of;
use table::{Library, library_of};

pub const RULE: &str = "second-library";

const ADAPTER_FOLDERS: &[&str] = &["adapter", "adapters", "backends", "interop", "resolvers", "scripts"];

type Users<'f> = BTreeMap<&'static str, (&'static Library, BTreeMap<&'f str, &'f Import>)>;

fn set_apart(file: &str) -> bool {
    let (folders, name) = file.rsplit_once('/').unwrap_or(("", file));
    name == "build.rs"
        || name.ends_with(".d.ts")
        || name.contains(".config.")
        || name.to_ascii_lowercase().contains("adapter")
        || folders.split('/').any(|folder| ADAPTER_FOLDERS.contains(&folder))
}

fn used(stated: &Stated) -> Vec<(&'static Library, &Import)> {
    let own = |import: &Import| stated.family == Family::Rust && stated.imports.contains(&import.module_root());
    stated
        .libraries
        .iter()
        .filter(|import| !own(import))
        .filter_map(|import| library_of(stated.family, &import.module).map(|library| (library, import)))
        .collect()
}

fn required(files: &[Stated], package: &str, library: &Library) -> bool {
    files.iter().filter(|stated| stated.package == package).any(|stated| {
        stated.libraries.iter().any(|import| {
            library
                .required_by
                .iter()
                .any(|name| imports_of(&import.module, '/', name))
        })
    })
}

fn found(files: &[Stated], package: &str, job: &str, users: &Users, findings: &mut Vec<Finding>) {
    let Some((&kept, (_, kept_files))) = users.iter().max_by_key(|(_, (_, using))| using.len()) else {
        return;
    };
    let count = kept_files.len();
    for (&name, (library, using)) in users.iter().filter(|(name, _)| **name != kept) {
        if using.len() == count || required(files, package, library) {
            continue;
        }
        for (file, import) in using {
            let plural = if count == 1 { "file uses" } else { "files use" };
            let message =
                format!("This imports {name} for {job}, but {count} {plural} {kept}. Use {kept} here as well.");
            findings.push(super::finding(
                file,
                (import.line, import.column),
                RULE,
                format!("{job}:{name}"),
                message,
            ));
        }
    }
}

pub fn findings(files: &[Stated]) -> Vec<Finding> {
    let mut groups: BTreeMap<(Family, &str, &'static str), Users> = BTreeMap::new();
    for stated in files.iter().filter(|stated| !set_apart(&stated.file)) {
        let used = used(stated);
        let jobs: BTreeSet<&str> = used.iter().map(|(library, _)| library.job).collect();
        for job in jobs {
            let mut of_job: Vec<_> = used.iter().filter(|(library, _)| library.job == job).collect();
            of_job.sort_by_key(|(_, import)| (import.line, import.column));
            let (library, import) = of_job[0];
            if of_job.iter().any(|(other, _)| other.name != library.name) {
                continue;
            }
            let users = groups
                .entry((stated.family, stated.package.as_str(), library.job))
                .or_default();
            let (_, using) = users.entry(library.name).or_insert((library, BTreeMap::new()));
            using.insert(stated.file.as_str(), import);
        }
    }
    let mut findings = Vec::new();
    for ((_, package, job), users) in &groups {
        found(files, package, job, users, &mut findings);
    }
    findings
}
