//! `schema-source.mts`: the dependencies of every package.json above a file, and whether the top one's project keeps
//! migrations (then the schema comes from them and the rule stays quiet).
use super::migrations::is_migration_file;
use crate::typescript::rules::tree_sitter::grammar::ancestor_directories;
use crate::typescript::rules::tree_sitter::json::{Json, parse};
use std::collections::{HashMap, HashSet};
use std::sync::{LazyLock, Mutex};

pub struct SchemaSource {
    pub dependencies: HashSet<String>,
    pub from_migrations: bool,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Store {
    TypeOrm,
    MikroOrm,
    Drizzle,
}

struct Manifest {
    file: String,
    names: Option<Vec<String>>,
}

const DEPENDENCY_SECTIONS: [&str; 4] = [
    "dependencies",
    "devDependencies",
    "peerDependencies",
    "optionalDependencies",
];
const SKIPPED_FOLDERS: [&str; 5] = ["node_modules", "dist", "build", "coverage", "out"];
const MAX_DEPTH: usize = 6;
const MIGRATION_FOLDERS: [&str; 4] = ["migrations", "migration", "migrate", "drizzle"];
const MYSQL_DRIVERS: [&str; 6] = [
    "mysql",
    "mysql2",
    "mariadb",
    "@planetscale/database",
    "@mikro-orm/mysql",
    "@mikro-orm/mariadb",
];
const POSTGRES_DRIVERS: [&str; 7] = [
    "pg",
    "postgres",
    "pg-promise",
    "@neondatabase/serverless",
    "@vercel/postgres",
    "@electric-sql/pglite",
    "@mikro-orm/postgresql",
];
const MIKRO_ORM_UNINDEXED: [&str; 2] = ["@mikro-orm/postgresql", "@mikro-orm/mssql"];

static WALKED: LazyLock<Mutex<HashMap<String, bool>>> = LazyLock::new(Default::default);

/// `path.dirname` of an absolute path.
fn dirname(path: &str) -> String {
    match path.rfind('/') {
        Some(0) => "/".to_string(),
        Some(slash) => path[..slash].to_string(),
        None => ".".to_string(),
    }
}

fn join(directory: &str, name: &str) -> String {
    if directory.ends_with('/') {
        format!("{directory}{name}")
    } else {
        format!("{directory}/{name}")
    }
}

fn basename(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// `manifestAt`: a package.json that is not a JSON object (unreadable), or one with a dependency section.
fn manifest_at(directory: &str) -> Option<Manifest> {
    let file = join(directory, "package.json");
    if std::fs::metadata(&file).is_err() {
        return None;
    }
    let text = std::fs::read(&file)
        .map(|bytes| crate::engine::encoding::typescript_lossy(&bytes))
        .unwrap_or_default();
    let Some(value @ Json::Object(..)) = parse(&text) else {
        return Some(Manifest { file, names: None });
    };
    if !DEPENDENCY_SECTIONS.iter().any(|section| value.field(section).is_some()) {
        return None;
    }
    let names = DEPENDENCY_SECTIONS
        .iter()
        .filter_map(|section| value.field(section))
        .flat_map(|entries| match entries {
            Json::Object(..) | Json::List(..) => entries.keys(),
            _ => Vec::new(),
        });
    Some(Manifest {
        file,
        names: Some(names.collect()),
    })
}

fn nearest_manifest(directory: &str) -> Option<Manifest> {
    ancestor_directories(directory)
        .iter()
        .find_map(|current| manifest_at(current))
}

fn manifests_above(directory: &str) -> Vec<Manifest> {
    let mut manifests = Vec::new();
    let mut next = nearest_manifest(directory);
    while let Some(manifest) = next {
        let folder = dirname(&manifest.file);
        let parent = dirname(&folder);
        next = if parent == folder {
            None
        } else {
            nearest_manifest(&parent)
        };
        manifests.push(manifest);
    }
    manifests
}

fn is_migration_entry(root: &str, directory: &str, name: &str) -> bool {
    let relative = directory
        .strip_prefix(root)
        .map(|rest| rest.trim_start_matches('/'))
        .unwrap_or(directory);
    let relative = if relative.is_empty() {
        name.to_string()
    } else {
        format!("{relative}/{name}")
    };
    MIGRATION_FOLDERS.contains(&basename(directory)) && is_migration_file(&relative)
}

fn is_walked(directory: &str, depth: usize, name: &str) -> bool {
    let migration_folder = MIGRATION_FOLDERS.contains(&name) || MIGRATION_FOLDERS.contains(&basename(directory));
    depth < MAX_DEPTH
        && !name.starts_with('.')
        && !SKIPPED_FOLDERS.contains(&name)
        && (depth < MAX_DEPTH - 1 || migration_folder)
}

/// `hasMigrations`: a migration file in a migration folder, six folders deep at most (the last level only inside or
/// for migration folders), skipping hidden and build folders.
fn has_migrations(root: &str) -> bool {
    if let Some(known) = WALKED.lock().ok().and_then(|walked| walked.get(root).copied()) {
        return known;
    }
    let mut pending = vec![(root.to_string(), 0)];
    let mut index = 0;
    let mut found = false;
    while index < pending.len() && !found {
        let (directory, depth) = pending[index].clone();
        index += 1;
        let Ok(entries) = std::fs::read_dir(&directory) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(kind) = entry.file_type() else { continue };
            let name = entry.file_name().to_string_lossy().into_owned();
            if kind.is_file() && is_migration_entry(root, &directory, &name) {
                found = true;
                break;
            }
            if kind.is_dir() && is_walked(&directory, depth, &name) {
                pending.push((join(&directory, &name), depth + 1));
            }
        }
    }
    if let Ok(mut walked) = WALKED.lock() {
        walked.insert(root.to_string(), found);
    }
    found
}

/// `schemaSource`: from the folder of the file being linted.
pub fn schema_source(directory: &str) -> SchemaSource {
    let manifests = manifests_above(directory);
    let dependencies = manifests
        .iter()
        .flat_map(|manifest| manifest.names.iter().flatten().cloned())
        .collect();
    let from_migrations = manifests.last().is_some_and(|top| has_migrations(&dirname(&top.file)));
    SchemaSource {
        dependencies,
        from_migrations,
    }
}

/// `indexesItself`: whether the database the project uses indexes a foreign-key column on its own.
pub fn indexes_itself(source: &SchemaSource, store: Store) -> bool {
    let has = |names: &[&str]| names.iter().any(|name| source.dependencies.contains(*name));
    if store == Store::MikroOrm {
        return !has(&MIKRO_ORM_UNINDEXED);
    }
    has(&MYSQL_DRIVERS) && !has(&POSTGRES_DRIVERS)
}
