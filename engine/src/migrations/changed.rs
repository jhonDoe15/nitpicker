use super::layout::{Compare, Migration};
use super::sql;

pub const RULE: &str = "migration-changed";

pub struct Version {
    pub migration: Migration,
    pub text: String,
}

fn code(text: &str) -> String {
    let mut out = String::new();
    let mut chars = text.chars().peekable();
    let mut quote = None;
    while let Some(next) = chars.next() {
        match quote {
            Some(close) => {
                out.push(next);
                if next == '\\' {
                    out.extend(chars.next());
                } else if next == close {
                    quote = None;
                }
            }
            None if next == '/' && chars.peek() == Some(&'/') => {
                while chars.next_if(|c| *c != '\n').is_some() {}
            }
            None if next == '/' && chars.peek() == Some(&'*') => {
                let mut last = ' ';
                for inside in chars.by_ref() {
                    if last == '*' && inside == '/' {
                        break;
                    }
                    last = inside;
                }
            }
            None if next.is_whitespace() => {}
            None => {
                out.push(next);
                quote = matches!(next, '\'' | '"' | '`').then_some(next);
            }
        }
    }
    out.replace(",)", ")").replace(",}", "}")
}

fn key(version: &Version) -> String {
    let text = version
        .text
        .strip_prefix('\u{feff}')
        .unwrap_or(&version.text)
        .replace("\r\n", "\n");
    match version.migration.compare {
        Compare::Bytes => text.trim_end_matches('\n').to_string(),
        Compare::Statements if version.migration.name.ends_with(".sql") => {
            sql::statements(sql::up_section(&text))
                .iter()
                .map(|statement| {
                    statement
                        .iter()
                        .map(|token| format!("{:?}{}\u{1}", token.kind, token.text))
                        .collect::<String>()
                })
                .collect::<Vec<_>>()
                .join("\u{2}")
        }
        Compare::Statements => code(&text),
    }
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
    pub file: String,
    pub line: usize,
    pub message: String,
}

pub fn changed(base: &[Version], head: &[Version]) -> Vec<Changed> {
    let at_head = |path: &str| head.iter().find(|version| version.migration.path == path);
    let added: Vec<(&Version, String)> = head
        .iter()
        .filter(|version| {
            !base
                .iter()
                .any(|old| old.migration.path == version.migration.path)
        })
        .map(|version| (version, key(version)))
        .collect();
    base.iter()
        .filter_map(|old| {
            let path = &old.migration.path;
            let before = key(old);
            if let Some(new) = at_head(path) {
                return (before != key(new)).then(|| Changed {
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
            if moved.iter().any(|new| new.name == old.migration.name) {
                return None;
            }
            if !head.iter().any(|version| version.migration.set == old.migration.set) && moved.is_empty() {
                return None;
            }
            let what = moved.first().map_or("deletes".to_string(), |new| format!("renames it to {}", new.path));
            Some(Changed {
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
