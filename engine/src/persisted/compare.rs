use super::java::{self, Entity, Enum, File, Stored};
use std::collections::HashMap;

pub struct Finding {
    pub file: String,
    pub line: usize,
    pub message: String,
}

pub struct Source {
    pub path: String,
    pub text: String,
}

struct Project {
    files: Vec<File>,
}

pub(super) fn qualified(package: &str, name: &str) -> String {
    if package.is_empty() {
        name.to_string()
    } else {
        format!("{package}.{name}")
    }
}

struct Persisted<'a> {
    stored: Stored,
    column: &'a str,
    owner: String,
    value: &'a Enum,
}

impl Project {
    fn read(sources: &[Source]) -> Project {
        let files = sources
            .iter()
            .filter(|source| source.path.ends_with(".java") && java::relevant(&source.text))
            .filter_map(|source| java::read(&source.path, &source.text))
            .collect();
        Project { files }
    }

    fn resolve<'a>(
        &'a self,
        enums: &HashMap<String, Vec<&'a Enum>>,
        file: &File,
        entity: &Entity,
        written: &str,
    ) -> Option<&'a Enum> {
        let mut scope = entity.name.as_str();
        let nested = loop {
            let name = qualified(&file.package, &format!("{scope}.{written}"));
            if enums.contains_key(&name) {
                break Some(name);
            }
            match scope.rsplit_once('.') {
                Some((outer, _)) => scope = outer,
                None => break None,
            }
        };
        let suffix = format!(".{written}");
        let inheritable = entity.extends
            && enums
                .values()
                .flatten()
                .any(|value| value.name.ends_with(&suffix));
        if nested.is_none() && inheritable {
            return None;
        }
        let first_part = format!(".{}", written.split('.').next().unwrap_or(written));
        let imported = file
            .imports
            .iter()
            .find(|import| import.ends_with(&first_part));
        let candidates: Vec<String> = if let Some(nested) = nested {
            vec![nested]
        } else if let Some(import) = imported {
            let rest = written
                .split_once('.')
                .map_or(String::new(), |(_, rest)| format!(".{rest}"));
            vec![format!("{import}{rest}")]
        } else {
            let mut found = vec![qualified(&file.package, written), written.to_string()];
            found.dedup();
            if !found.iter().any(|name| enums.contains_key(name)) {
                found = file
                    .imports
                    .iter()
                    .filter_map(|import| import.strip_suffix(".*"))
                    .map(|package| qualified(package, written))
                    .collect();
            }
            found
        };
        let mut matches = candidates
            .iter()
            .filter_map(|name| enums.get(name))
            .flatten();
        let first = matches.next()?;
        matches.next().is_none().then_some(*first)
    }

    fn persisted(&self) -> HashMap<(&str, &str, &str), Persisted<'_>> {
        let mut enums: HashMap<String, Vec<&Enum>> = HashMap::new();
        for file in &self.files {
            for value in &file.enums {
                enums
                    .entry(qualified(&file.package, &value.name))
                    .or_default()
                    .push(value);
            }
        }
        let converted: Vec<&str> = self
            .files
            .iter()
            .flat_map(|file| {
                file.converted.iter().flat_map(|written| {
                    let imported = file
                        .imports
                        .iter()
                        .find(|import| import.ends_with(&format!(".{written}")));
                    let local = qualified(&file.package, written);
                    imported
                        .cloned()
                        .into_iter()
                        .chain([local, written.clone()])
                })
            })
            .filter_map(|name| enums.get_key_value(&name).map(|(known, _)| known.as_str()))
            .collect();
        let mut found = HashMap::new();
        for file in &self.files {
            for entity in &file.entities {
                for field in &entity.fields {
                    let Some(value) = self.resolve(&enums, file, entity, &field.type_name) else {
                        continue;
                    };
                    let full = enums
                        .iter()
                        .find(|(_, known)| known.iter().any(|one| std::ptr::eq(*one, value)))
                        .map(|(name, _)| name.as_str());
                    if full.is_some_and(|full| converted.contains(&full)) {
                        continue;
                    }
                    found.insert(
                        (
                            file.path.as_str(),
                            entity.name.as_str(),
                            field.name.as_str(),
                        ),
                        Persisted {
                            stored: field.stored,
                            column: &field.column,
                            owner: entity.name.clone(),
                            value,
                        },
                    );
                }
            }
        }
        found
    }
}

fn snake(name: &str) -> String {
    let mut out = String::new();
    for letter in name.chars() {
        if letter.is_uppercase() && !out.is_empty() {
            out.push('_');
        }
        out.extend(letter.to_lowercase());
    }
    out
}

pub(super) fn word(text: &str, wanted: &str) -> bool {
    text.split(|letter: char| !(letter.is_alphanumeric() || letter == '_'))
        .any(|found| found == wanted)
}

pub(super) fn rewritten(changes: &[&Source], column: &str, constants: &[String]) -> bool {
    let names = [column.to_lowercase(), snake(column)];
    changes.iter().any(|change| {
        let text = change.text.to_lowercase();
        let changes_rows = ["update", "alter", "delete", "modifydatatype"]
            .iter()
            .any(|verb| word(&text, verb));
        let renames_type = text.contains("alter type")
            && constants.iter().any(|one| word(&text, &one.to_lowercase()));
        renames_type || changes_rows && names.iter().any(|name| word(&text, name))
    })
}

fn harm(stored: Stored, base: &[String], head: &[String]) -> Option<String> {
    match stored {
        Stored::Name => base
            .iter()
            .find(|constant| !head.contains(constant))
            .map(|gone| {
                format!("removes or renames {gone}. Rows that hold the name {gone} no longer load")
            }),
        Stored::Position => {
            let (at, old) = base.iter().enumerate().find(|(at, constant)| {
                *at >= head.len() || head[*at] != **constant && head.contains(*constant)
            })?;
            Some(match head.get(at) {
                Some(new) => {
                    format!("moves {old}. Rows that hold the position {at} now read as {new}")
                }
                None => format!("drops {old}. Rows that hold the position {at} no longer load"),
            })
        }
    }
}

pub fn findings(base: &[Source], head: &[Source], changes: &[&Source]) -> Vec<Finding> {
    let overridden = |source: &Source| source.path.rsplit('/').next() == Some("orm.xml");
    if head.iter().any(overridden) {
        return Vec::new();
    }
    let (base, head) = (Project::read(base), Project::read(head));
    let before = base.persisted();
    let mut fields: Vec<_> = head.persisted().into_iter().collect();
    fields.sort_by(|left, right| left.0.cmp(&right.0));
    let mut found: Vec<Finding> = Vec::new();
    for (key, now) in fields {
        let Some(then) = before.get(&key) else {
            continue;
        };
        if then.stored != now.stored || then.value.name != now.value.name {
            continue;
        }
        let Some(harm) = harm(now.stored, &then.value.constants, &now.value.constants) else {
            continue;
        };
        let reported = found
            .iter()
            .any(|finding| finding.file == now.value.path && finding.line == now.value.line);
        if reported || rewritten(changes, now.column, &then.value.constants) {
            continue;
        }
        let stored = match now.stored {
            Stored::Position => "position",
            Stored::Name => "name",
        };
        found.push(Finding {
            file: now.value.path.clone(),
            line: now.value.line,
            message: format!(
                "{enumeration} is stored by {stored} in {entity}.{name}, and this change {harm}. \
                 Keep the stored constants, or add a migration that rewrites the rows.",
                enumeration = now.value.name,
                entity = now.owner,
                name = key.2,
            ),
        });
    }
    found
}
