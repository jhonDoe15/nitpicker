//! `foreign-feature-persistence`: a feature that uses another feature's entities or data access.
use super::super::persistence::Persistence;
use crate::project::exceptions::Exceptions;
use crate::project::exceptions::sentence::Entry;
use crate::project::facts::Import;
use crate::project::facts::collisions::passed_on;
use crate::project::features::{Feature, Role, Roles};
use crate::project::rows::Row;
use std::collections::{HashMap, HashSet};

const RULE: &str = "foreign-feature-persistence";

/// What the rule reads of the project's modules.
pub struct Modules<'f> {
    pub persistence: HashMap<&'f str, Persistence>,
    pub imports: &'f [Import],
}

/// A step along re-exports: the name of a module, and the modules on the way there.
struct Step<'f> {
    file: &'f str,
    name: &'f str,
    via: Vec<&'f str>,
}

/// The modules with persistence that an import leads to, each with the modules that re-export it.
fn targets<'f>(
    import: &'f Import,
    modules: &Modules<'f>,
    reexports: &HashMap<&str, Vec<&'f Import>>,
) -> Vec<(&'f str, Vec<&'f str>)> {
    if modules.persistence.contains_key(&*import.to) {
        return vec![(&import.to, Vec::new())];
    }
    let mut found: Vec<(&str, Vec<&str>)> = Vec::new();
    let mut seen = HashSet::new();
    let first = |name: &'f str| Step {
        file: &import.to,
        name,
        via: Vec::new(),
    };
    let mut open: Vec<Step> = import.names.iter().map(|name| first(&name.name)).collect();
    let mut at = 0;
    while at < open.len() {
        let Step { file, name, ref via } = open[at];
        let is_hit = !via.is_empty() && modules.persistence.contains_key(file);
        at += 1;
        if !seen.insert((file, name)) {
            continue;
        }
        if is_hit {
            if found.iter().all(|(known, _)| *known != file) {
                found.push((file, via.clone()));
            }
            continue;
        }
        let via = [&via[..], &[file]].concat();
        for reexport in reexports.get(file).into_iter().flatten() {
            let names = reexport.names.iter().filter_map(|entry| passed_on(entry, name));
            open.extend(names.map(|name| Step {
                file: &reexport.to,
                name,
                via: via.clone(),
            }));
        }
    }
    found
}

fn name_of(feature: &Feature) -> &str {
    let directory = &feature.directory;
    directory.rsplit_once('/').map_or(directory, |(_, name)| name)
}

fn row(import: &Import, target: (&str, Persistence), via: &[&str], [source, feature]: [&Feature; 2]) -> Row {
    let (path, kind) = target;
    let kind = match kind {
        Persistence::Entity => "persistent entity",
        Persistence::DataAccess => "data access module",
    };
    let importer = &*import.from;
    let through = if via.is_empty() {
        String::new()
    } else {
        format!(" through {}", via.join(", "))
    };
    let (source, feature) = (name_of(source), name_of(feature));
    let entry = Entry {
        rule: RULE,
        path: importer,
        ..Entry::default()
    };
    let message = format!(
        "Use feature {feature} through its services, not its persistence: {importer} in feature {source} uses its \
         {kind} {path}{through}. Call a service {feature} exposes on its public face, or keep a read model of your \
         own fed by {feature}'s events or queries. {}",
        entry.sentence()
    );
    Row::enforceable(RULE, importer, format!("foreign-persistence:{path}"), message)
}

pub fn rows(modules: &Modules, roles: &Roles, exceptions: &Exceptions) -> Vec<Row> {
    if modules.persistence.is_empty() {
        return Vec::new();
    }
    let imports = || modules.imports.iter().filter(|import| import.from != import.to);
    let mut reexports: HashMap<&str, Vec<&Import>> = HashMap::new();
    for import in imports().filter(|import| import.reexport) {
        reexports.entry(&import.from).or_default().push(import);
    }
    let mut seen = HashSet::new();
    let mut rows = Vec::new();
    for import in imports() {
        let found = targets(import, modules, &reexports);
        if found.is_empty() {
            continue;
        }
        let Role::Feature(source) = roles.of(&import.from) else {
            continue;
        };
        for (target, via) in found {
            let Role::Feature(feature) = roles.of(target) else {
                continue;
            };
            if feature.directory == source.directory || !seen.insert((&*import.from, target)) {
                continue;
            }
            if !exceptions.excepts(RULE, &[target]) && !exceptions.excepts(RULE, &[&import.from]) {
                let kind = modules.persistence[target];
                rows.push(row(import, (target, kind), &via, [&source, &feature]));
            }
        }
    }
    rows
}
