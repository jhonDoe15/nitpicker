mod changed;
mod dialect;
mod layout;
mod not_null;
mod scope;
mod sql;

use crate::cli::args;
use crate::engine::report;
use crate::persisted::{self, Source};
use layout::{Migration, Runner};
use scope::Config;
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};

const PASS: &str = "migrations";

struct Tree {
    sources: Vec<Source>,
    migrations: Vec<changed::Version>,
    configs: Vec<Config>,
}

fn relative(root: &Path, listed: &str) -> String {
    let path = Path::new(listed);
    let inside = path.strip_prefix(root).unwrap_or(path);
    inside.to_string_lossy().replace('\\', "/")
}

fn tree(root: &str, list: &str) -> Tree {
    let root = std::path::absolute(root).unwrap_or_else(|_| PathBuf::from(root));
    let names: Vec<String> = args::lines(list)
        .iter()
        .map(|line| relative(&root, line.trim()))
        .collect();
    let read = |name: &str| {
        std::fs::read(root.join(name))
            .ok()
            .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
    };
    let configs: Vec<Config> = names
        .iter()
        .filter(|name| dialect::is_config(name))
        .filter_map(|name| {
            Some(Config {
                path: name.clone(),
                text: read(name)?,
            })
        })
        .collect();
    let sources = names
        .iter()
        .filter(|name| is_source(name))
        .filter_map(|name| {
            Some(Source {
                path: name.clone(),
                text: read(name)?,
            })
        })
        .collect();
    let mut migrations: Vec<changed::Version> = names
        .iter()
        .filter_map(|name| layout::migration(name))
        .filter_map(|mut migration| {
            if migration.runner == Runner::Numbered && uses_sqlx(&configs, &migration.path) {
                migration.runner = Runner::Sqlx;
            }
            Some(changed::Version {
                text: read(&migration.path)?,
                migration,
            })
        })
        .collect();
    migrations.sort_by(|left, right| layout::order(&left.migration, &right.migration));
    Tree {
        sources,
        migrations,
        configs,
    }
}

const TEST_SOURCES: [&str; 3] = ["src/test/", "src/testFixtures/", "src/integrationTest/"];

fn is_source(name: &str) -> bool {
    !TEST_SOURCES.iter().any(|tests| name.contains(tests))
        && [".java", ".sql", ".xml", ".yaml", ".yml"]
            .iter()
            .any(|end| name.ends_with(end))
}

fn moves_data(path: &str) -> bool {
    let lower = format!("/{}", path.to_lowercase());
    layout::migration(path).is_some()
        || lower.ends_with(".sql")
        || ["changelog", "liquibase", "/db/"]
            .iter()
            .any(|mark| lower.contains(mark))
}

fn rows(rule: &str, found: &[persisted::Finding]) -> Vec<Value> {
    found
        .iter()
        .map(|one| finding(&one.file, rule, one.line, &one.message))
        .collect()
}

fn enums(base: &Tree, head: &Tree) -> Vec<Value> {
    let texts = |tree: &'_ Tree| -> std::collections::HashSet<(String, String)> {
        tree.sources
            .iter()
            .map(|source| (source.path.clone(), source.text.clone()))
            .collect()
    };
    let (old, new) = (texts(base), texts(head));
    let an_enum_changed = old
        .symmetric_difference(&new)
        .any(|(path, text)| path.ends_with(".java") && text.contains("enum "));
    if !an_enum_changed {
        return Vec::new();
    }
    let changes: Vec<&Source> = head
        .sources
        .iter()
        .filter(|source| !old.contains(&(source.path.clone(), source.text.clone())))
        .filter(|source| moves_data(&source.path))
        .collect();
    let found = persisted::findings(&base.sources, &head.sources, &changes);
    rows(persisted::RULE, &found)
}

fn changed_sources<'a>(base: &Tree, head: &'a Tree) -> Vec<&'a Source> {
    let old: std::collections::HashSet<(&str, &str)> = base
        .sources
        .iter()
        .map(|source| (source.path.as_str(), source.text.as_str()))
        .collect();
    head.sources
        .iter()
        .filter(|source| !old.contains(&(source.path.as_str(), source.text.as_str())))
        .collect()
}

fn stored_json(base: &Tree, head: &Tree) -> Vec<Value> {
    let changed = changed_sources(base, head);
    if !changed.iter().any(|source| source.path.ends_with(".java")) {
        return Vec::new();
    }
    let changes: Vec<&Source> = changed
        .into_iter()
        .filter(|source| moves_data(&source.path))
        .collect();
    let found = persisted::json::findings(&base.sources, &head.sources, &changes);
    rows(persisted::json::RULE, &found)
}

fn uses_sqlx(configs: &[Config], path: &str) -> bool {
    scope::nearest(configs, path, |config| config.path.ends_with("Cargo.toml"))
        .iter()
        .any(|config| config.text.contains("sqlx"))
}

const VALIDATION_OFF: &str =
    r"(?i)(validate-?on-?migrate\s*[:=>]\s*false|clean-?on-?validation-?error\s*[:=>]\s*true)";
const MISSING_IGNORED: &str = r"(?i)ignore-?migration-?patterns.*:\s*missing";

fn allows(config: &Config, pattern: &regex::Regex) -> bool {
    let name = config.path.rsplit('/').next().unwrap_or_default();
    let profile = ["-dev.", "-test.", "-local."]
        .iter()
        .any(|profile| name.contains(profile));
    !profile
        && config.text.lines().any(|line| {
            let line = line.trim_start();
            !["#", "//", "<!--"]
                .iter()
                .any(|mark| line.starts_with(mark))
                && pattern.is_match(line)
        })
}

fn allowed(head: &Tree, path: &str, pattern: &str) -> bool {
    let pattern = regex::Regex::new(pattern).expect("pattern");
    let flyway =
        |migration: &Migration| matches!(migration.runner, Runner::Flyway | Runner::FlywayCode);
    let mine = head
        .migrations
        .iter()
        .map(|version| &version.migration)
        .filter(|migration| flyway(migration));
    head.configs
        .iter()
        .filter(|config| allows(config, &pattern))
        .any(|config| {
            config.covers(path) || !mine.clone().any(|migration| config.covers(&migration.path))
        })
}

fn finding(file: &str, rule: &str, line: usize, message: &str) -> Value {
    report::finding(file, rule, (line, 1), None, message, Map::new())
}

fn not_null(base: &Tree, head: &Tree) -> Vec<Value> {
    let known = |migration: &Migration| {
        base.migrations
            .iter()
            .any(|old| old.migration.path == migration.path)
    };
    let mut schemas: std::collections::HashMap<&str, not_null::Schema> =
        std::collections::HashMap::new();
    let mut found = Vec::new();
    for version in &head.migrations {
        let migration = &version.migration;
        let new = !known(migration);
        if matches!(migration.runner, Runner::Code | Runner::FlywayCode) {
            if new && let Some(schema) = schemas.get_mut(migration.set.as_str()) {
                schema.forget();
            }
            continue;
        }
        let failures = schemas
            .entry(&migration.set)
            .or_default()
            .apply(&version.text, new);
        if failures.is_empty() {
            continue;
        }
        let set: Vec<&str> = head
            .migrations
            .iter()
            .filter(|other| other.migration.set == migration.set)
            .map(|other| other.text.as_str())
            .collect();
        if dialect::postgres(
            &migration.path,
            &set,
            dialect::declared(&head.configs, &migration.path),
        ) {
            found.extend(failures.iter().map(|failure| {
                finding(
                    &migration.path,
                    not_null::RULE,
                    failure.line,
                    &failure.message,
                )
            }));
        }
    }
    found
}

pub fn findings(base: (&str, &str), head: (&str, &str), json: bool) -> Vec<Value> {
    let (base, head) = (tree(base.0, base.1), tree(head.0, head.1));
    let mut found = not_null(&base, &head);
    found.extend(enums(&base, &head));
    if json {
        found.extend(stored_json(&base, &head));
    }
    let edits = changed::changed(&base.migrations, &head.migrations);
    let tolerated = |change: &changed::Changed| {
        let flyway = base.migrations.iter().any(|old| {
            old.migration.path == change.file
                && matches!(old.migration.runner, Runner::Flyway | Runner::FlywayCode)
        });
        flyway
            && (allowed(&head, &change.file, VALIDATION_OFF)
                || change.deleted && allowed(&head, &change.file, MISSING_IGNORED))
    };
    found.extend(
        edits
            .iter()
            .filter(|change| !tolerated(change))
            .map(|change| finding(&change.file, changed::RULE, change.line, &change.message)),
    );
    found
}

pub fn run(rest: &[String]) {
    let mut arguments = crate::cli::Args::new(PASS, rest);
    let (mut root, mut files, mut base, mut base_files, mut out) = (None, None, None, None, None);
    let mut json = false;
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--stored-json" => json = true,
            "--root" => root = Some(arguments.value("--root")),
            "--files" => files = Some(arguments.value("--files")),
            "--base" => base = Some(arguments.value("--base")),
            "--base-files" => base_files = Some(arguments.value("--base-files")),
            "--out" => out = Some(arguments.value("--out")),
            _ => arguments.unknown(&argument),
        }
    }
    let root = arguments.required(root, "--root");
    let files = arguments.required(files, "--files");
    let base = arguments.required(base, "--base");
    let base_files = arguments.required(base_files, "--base-files");
    let mut report = report::header(PASS);
    report["findings"] = json!(findings((&base, &base_files), (&root, &files), json));
    args::emit(out.as_deref(), &report.to_string());
}
