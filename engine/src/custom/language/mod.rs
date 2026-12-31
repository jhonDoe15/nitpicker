//! What a rule file may name for each language: node kinds, their fields, and the snippets a `pattern` holds.
use std::sync::atomic::{AtomicU64, Ordering};
pub(crate) mod java;
pub(crate) mod rust;
pub(crate) mod typescript;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    TypeScript,
    JavaScript,
    Java,
    Rust,
    Python,
}

pub const NAMES: &str = "typescript, javascript, java, rust or python";

impl Language {
    pub fn is_script(self) -> bool {
        matches!(self, Language::TypeScript | Language::JavaScript)
    }

    /// The language whose pass runs the rules of this one.
    pub fn family(self) -> Language {
        if self.is_script() { Language::TypeScript } else { self }
    }

    pub fn named(name: &str) -> Option<Language> {
        match name {
            "typescript" => Some(Language::TypeScript),
            "javascript" => Some(Language::JavaScript),
            "java" => Some(Language::Java),
            "python" => Some(Language::Python),
            "rust" => Some(Language::Rust),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Language::TypeScript => "typescript",
            Language::JavaScript => "javascript",
            Language::Java => "java",
            Language::Rust => "rust",
            Language::Python => "python",
        }
    }

    pub fn tree(self) -> &'static str {
        match self {
            Language::Java => "PMD 7 Java",
            Language::Rust => "tree-sitter-rust",
            Language::Python => "Ruff",
            _ => "ESTree (typescript-eslint)",
        }
    }

    pub fn knows_kind(self, kind: &str) -> bool {
        match self {
            Language::Java => java::kinds().any(|known| known == kind),
            Language::Python => crate::python::tree::KINDS.contains(&kind),
            Language::Rust => rust::kinds().any(|known| known == kind),
            _ => typescript::fields(kind).is_some(),
        }
    }

    /// Whether `field` is a field of `kind`, or of any kind when the kind is not known.
    pub fn knows_field(self, kind: Option<&str>, field: &str) -> bool {
        match (self, kind) {
            (Language::Java | Language::Python, _) => false,
            (Language::Rust, Some(kind)) => {
                rust::fields(kind).is_some_and(|mut fields| fields.any(|known| known == field))
            }
            (Language::Rust, None) => rust::all_fields().any(|known| known == field),
            (_, Some(kind)) => typescript::fields(kind).is_some_and(|mut fields| fields.any(|known| known == field)),
            (_, None) => typescript::all_fields().any(|known| known == field),
        }
    }

    pub fn has_fields(self) -> bool {
        !matches!(self, Language::Java | Language::Python)
    }

    /// The kind of the node a pattern stands for, when the language can tell, or why the snippet does not parse.
    pub fn pattern(self, snippet: &str) -> Result<Option<String>, String> {
        match self {
            Language::Python => super::rust::pattern::python(snippet).map(|p| p.kind().map(str::to_string)),
            Language::Java => java::pattern(snippet),
            Language::Rust => rust::pattern(snippet),
            Language::TypeScript => typescript::pattern(snippet, true).map(Some),
            Language::JavaScript => typescript::pattern(snippet, false).map(Some),
        }
    }

    /// Why a Java XPath query cannot be read, if it cannot.
    pub fn xpath(self, query: &str) -> Result<(), String> {
        match java::unknown_names(query)?.as_slice() {
            [] => {
                let unproven = java::unproven(query).map(|what| format!("the engine is not proven on {what}"));
                let unrecorded = || java::unrecorded(query).map(|what| format!("the engine does not record {what}"));
                unproven.or_else(unrecorded).map_or(Ok(()), |why| {
                    Err(format!("{why}, and a custom rule has no PMD to fall back on"))
                })
            }
            names => Err(format!("{} is no PMD 7 Java node kind", names.join(", "))),
        }
    }

    /// Known kinds that look like `kind`, for the error message.
    pub fn near(self, kind: &str) -> Vec<&'static str> {
        let lower = kind.to_ascii_lowercase();
        let close = |known: &&'static str| distance(&known.to_ascii_lowercase(), &lower) <= 2.max(lower.len() / 6);
        let mut found: Vec<&'static str> = match self {
            Language::Python => crate::python::tree::KINDS.iter().copied().filter(close).collect(),
            Language::Java => java::kinds().filter(close).collect(),
            Language::Rust => rust::kinds().filter(close).collect(),
            _ => typescript::kinds().filter(close).collect(),
        };
        found.truncate(4);
        found
    }
}

fn distance(left: &str, right: &str) -> usize {
    let right: Vec<char> = right.chars().collect();
    let mut row: Vec<usize> = (0..=right.len()).collect();
    for (at, letter) in left.chars().enumerate() {
        let mut previous = row[0];
        row[0] = at + 1;
        for (index, other) in right.iter().enumerate() {
            let replaced = previous + usize::from(letter != *other);
            previous = row[index + 1];
            row[index + 1] = replaced.min(row[index] + 1).min(previous + 1);
        }
    }
    row[right.len()]
}

/// Writes the time spent and the findings per custom rule, for `debug_value("custom-stats")`.
pub fn write_stats<'a>(rows: impl Iterator<Item = (String, &'a (AtomicU64, AtomicU64))>) {
    let Some(path) = crate::engine::settings::debug_value("custom-stats") else {
        return;
    };
    let lines: String = rows
        .map(|(rule, (nanos, found))| {
            let milliseconds = nanos.load(Ordering::Relaxed) as f64 / 1e6;
            format!("{rule}\t{milliseconds:.3}\t{}\n", found.load(Ordering::Relaxed))
        })
        .collect();
    let _ = std::fs::write(path, format!("rule\tms\tfindings\n{lines}"));
}

/// Whether the children of `holder` that touch `start..end` all lie inside it, so the snippet is a run of whole
/// nodes and does not close a node it did not open.
fn whole(holder: tree_sitter::Node, start: usize, end: usize) -> bool {
    if holder.start_byte() == start && holder.end_byte() == end {
        return true;
    }
    let mut cursor = holder.walk();
    let touching: Vec<_> = holder
        .children(&mut cursor)
        .filter(|child| child.end_byte() > start && child.start_byte() < end)
        .collect();
    !touching.is_empty()
        && touching
            .iter()
            .all(|child| child.start_byte() >= start && child.end_byte() <= end)
}

#[cfg(test)]
mod tests;
