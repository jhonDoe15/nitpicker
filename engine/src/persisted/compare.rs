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

fn qualified(package: &str, name: &str) -> String {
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
        let nested = qualified(&file.package, &format!("{}.{written}", entity.name));
        let imported = file.imports.iter().find(|import| {
            import.ends_with(&format!(
                ".{}",
                written.split('.').next().unwrap_or(written)
            ))
        });
        let candidates: Vec<String> = if enums.contains_key(&nested) {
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

    fn persisted(&self) -> HashMap<(String, &str), Persisted<'_>> {
        let mut enums: HashMap<String, Vec<&Enum>> = HashMap::new();
        for file in &self.files {
            for value in &file.enums {
                enums
                    .entry(qualified(&file.package, &value.name))
                    .or_default()
                    .push(value);
            }
        }
        let converted: Vec<&String> = self.files.iter().flat_map(|file| &file.converted).collect();
        let mut found = HashMap::new();
        for file in &self.files {
            for entity in &file.entities {
                let owner = qualified(&file.package, &entity.name);
                for field in &entity.fields {
                    let Some(value) = self.resolve(&enums, file, entity, &field.type_name) else {
                        continue;
                    };
                    if converted
                        .iter()
                        .any(|name| value.name.rsplit('.').next() == Some(name.as_str()))
                    {
                        continue;
                    }
                    found.insert(
                        (owner.clone(), field.name.as_str()),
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

fn rewritten(changes: &[&Source], column: &str) -> bool {
    let names = [column.to_lowercase(), snake(column)];
    changes.iter().any(|change| {
        let text = change.text.to_lowercase();
        (text.contains("update") || text.contains("alter"))
            && names.iter().any(|name| text.contains(name))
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
            let (at, old) = base
                .iter()
                .enumerate()
                .find(|(at, constant)| head.get(*at) != Some(constant))?;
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
    if head.iter().any(|source| source.path.ends_with("orm.xml")) {
        return Vec::new();
    }
    let (base, head) = (Project::read(base), Project::read(head));
    let before = base.persisted();
    let mut fields: Vec<_> = head.persisted().into_iter().collect();
    fields.sort_by(|left, right| left.0.cmp(&right.0));
    let mut found: Vec<Finding> = Vec::new();
    for ((owner, name), now) in fields {
        let Some(then) = before.get(&(owner, name)) else {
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
        if reported || rewritten(changes, now.column) {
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
            ),
        });
    }
    found
}
