use std::collections::{HashMap, HashSet};

use super::layout::{Migration, Runner};
use super::sql;

pub const RULE: &str = "migration-changed";

pub struct Version {
    pub migration: Migration,
    pub text: String,
}

fn key(version: &Version) -> String {
    let text = version
        .text
        .strip_prefix('\u{feff}')
        .unwrap_or(&version.text)
        .replace("\r\n", "\n");
    match version.migration.runner {
        Runner::Numbered => sql::statements(sql::up_section(&text))
            .iter()
            .map(|statement| {
                statement
                    .iter()
                    .map(|token| format!("{:?}{}\u{1}", token.kind, token.text))
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\u{2}"),
        Runner::Flyway => text
            .lines()
            .filter(|line| !line.is_empty())
            .collect::<Vec<_>>()
            .join("\n"),
        _ => text.trim_end_matches('\n').to_string(),
    }
}

fn keeps_its_record(old: &Migration, new: &Migration) -> bool {
    new.name == old.name || matches!(old.runner, Runner::Numbered | Runner::Sqlx) && new.version == old.version
}

fn first_difference(base: &str, head: &str) -> usize {
    let same = base
        .lines()
        .zip(head.lines())
        .take_while(|(left, right)| left == right)
        .count();
    (same + 1).min(head.lines().count().max(1))
}

const HARM: &str = "A database that already ran it keeps the old result \
    or refuses to start, while a new database gets the new one.";

pub struct Changed {
    pub deleted: bool,
    pub file: String,
    pub line: usize,
    pub message: String,
}

pub fn changed(base: &[Version], head: &[Version]) -> Vec<Changed> {
    let mut at_head: HashMap<&str, &Version> = HashMap::new();
    for version in head {
        at_head.entry(&version.migration.path).or_insert(version);
    }
    let at_base: HashSet<&str> = base.iter().map(|old| old.migration.path.as_str()).collect();
    let sets_left: HashSet<_> = head.iter().map(|version| &version.migration.set).collect();
    let added: Vec<(&Version, String)> = head
        .iter()
        .filter(|version| !at_base.contains(version.migration.path.as_str()))
        .map(|version| (version, key(version)))
        .collect();
    base.iter()
        .filter(|old| old.migration.runner != Runner::Code)
        .filter_map(|old| {
            let path = &old.migration.path;
            let before = key(old);
            if let Some(new) = at_head.get(path.as_str()) {
                let edited = old.migration.runner != Runner::FlywayCode && before != key(new);
                return edited.then(|| Changed {
                    deleted: false,
                    file: path.clone(),
                    line: first_difference(&old.text, &new.text),
                    message: format!(
                        "Migration {path} is already on the base branch and this change edits it. {HARM} \
                         Restore it and add a new migration."
                    ),
                });
            }
            let moved = added
                .iter()
                .filter(|(_, after)| *after == before)
                .map(|(new, _)| &new.migration)
                .collect::<Vec<_>>();
            if moved.iter().any(|new| keeps_its_record(&old.migration, new)) {
                return None;
            }
            let removed_set = !sets_left.contains(&old.migration.set);
            let unrecorded = old.migration.runner == Runner::Numbered;
            if moved.is_empty() && (removed_set || unrecorded) {
                return None;
            }
            let what = moved
                .first()
                .map_or("deletes".to_string(), |new| format!("renames it to {}", new.path));
            Some(Changed {
                deleted: moved.is_empty(),
                file: path.clone(),
                line: 1,
                message: format!(
                    "Migration {path} is already on the base branch and this change {what}. {HARM} \
                     Keep it under its name."
                ),
            })
        })
        .collect()
}
