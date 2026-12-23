mod changed;
mod dialect;
mod layout;
mod not_null;
mod sql;

use crate::cli::args;
use crate::engine::report;
use layout::Migration;
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};

const PASS: &str = "migrations";

struct Tree {
    migrations: Vec<changed::Version>,
    configs: Vec<String>,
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
    let configs: Vec<(String, String)> = names
        .iter()
        .filter(|name| dialect::is_config(name))
        .filter_map(|name| Some((name.clone(), read(name)?)))
        .collect();
    let sqlx = configs
        .iter()
        .any(|(name, text)| name.ends_with("Cargo.toml") && text.contains("sqlx"));
    let mut migrations: Vec<changed::Version> = names
        .iter()
        .filter_map(|name| layout::migration(name, sqlx))
        .filter_map(|migration| {
            Some(changed::Version {
                text: read(&migration.path)?,
                migration,
            })
        })
        .collect();
    migrations.sort_by(|left, right| layout::order(&left.migration, &right.migration));
    Tree {
        migrations,
        configs: configs.into_iter().map(|(_, text)| text).collect(),
    }
}

fn validation_off(configs: &[String]) -> bool {
    let pattern = regex::Regex::new(
        r"(?i)(validate-?on-?migrate\s*[:=>]\s*false|clean-?on-?validation-?error\s*[:=>]\s*true)",
    )
    .expect("pattern");
    configs.iter().any(|text| pattern.is_match(text))
}

fn finding(file: &str, rule: &str, line: usize, message: &str) -> Value {
    report::finding(file, rule, (line, 1), None, message, Map::new())
}

fn not_null(base: &Tree, head: &Tree) -> Vec<Value> {
    let declared = dialect::declared(&head.configs);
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
        if !migration.name.ends_with(".sql") && !migration.path.ends_with(".sql") {
            continue;
        }
        let new = !known(migration);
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
        if dialect::postgres(&migration.path, &set, declared) {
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

pub fn findings(base: (&str, &str), head: (&str, &str)) -> Vec<Value> {
    let (base, head) = (tree(base.0, base.1), tree(head.0, head.1));
    let mut found = not_null(&base, &head);
    if !validation_off(&head.configs) {
        found.extend(
            changed::changed(&base.migrations, &head.migrations)
                .iter()
                .map(|changed| {
                    finding(&changed.file, changed::RULE, changed.line, &changed.message)
                }),
        );
    }
    found
}

pub fn run(rest: &[String]) {
    let mut arguments = crate::cli::Args::new(PASS, rest);
    let (mut root, mut files, mut base, mut base_files, mut out) = (None, None, None, None, None);
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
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
    report["findings"] = json!(findings((&base, &base_files), (&root, &files)));
    args::emit(out.as_deref(), &report.to_string());
}
