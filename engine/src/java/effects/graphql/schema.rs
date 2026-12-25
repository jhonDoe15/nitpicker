//! `graphql/Schema.java`: the GraphQL types that appear as list elements in the schema files of the class and
//! resource folders, with the types their fields reach. A file only extends the types found so far with its own
//! fields, so the answer depends on the order the folders list their files in, as in the Java pass.
use regex::Regex;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::Path;
use std::sync::LazyLock;

const WORD: &str = "[A-Za-z0-9_]";
const SPACE: &str = r"[\t\n\x0B\x0C\r ]";
const DEPTH: usize = 8;

fn pattern(text: &str) -> Regex {
    let text = text
        .replace(r"\w", WORD)
        .replace(r"\s", SPACE)
        .replace(r"\b", r"(?-u:\b)");
    Regex::new(&text).expect("pattern")
}

static COMMENT: LazyLock<Regex> = LazyLock::new(|| pattern(r"#[^\n]*"));
static LIST: LazyLock<Regex> = LazyLock::new(|| pattern(r"\[\s*([A-Za-z_]\w*)\s*!?\s*]"));
static NODE: LazyLock<Regex> = LazyLock::new(|| pattern(r"\bnode\s*:\s*([A-Za-z_]\w*)"));
static BLOCK: LazyLock<Regex> = LazyLock::new(|| pattern(r"\b(?:type|interface)\s+(\w+)[^{]*\{([^}]*)}"));
static FIELD: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?:\([^)]*\))?\s*:\s*\[?\s*([A-Za-z_]\w*)"));

fn is_schema(file: &Path) -> bool {
    let name = file.file_name().map(|name| name.to_string_lossy()).unwrap_or_default();
    file.is_file() && (name.ends_with(".graphqls") || name.ends_with(".graphql") || name.ends_with(".gqls"))
}

/// `Schema.listTypes`: `None` when no folder has a schema file.
pub fn list_types(directories: &[String]) -> Option<HashSet<String>> {
    let mut found = HashSet::new();
    let mut read = false;
    for directory in directories {
        let root = Path::new(if directory.is_empty() { "." } else { directory });
        if !root.is_dir() {
            continue;
        }
        let walked: Result<Vec<_>, _> = walkdir::WalkDir::new(root)
            .follow_root_links(false)
            .max_depth(DEPTH)
            .into_iter()
            .collect();
        let Ok(entries) = walked else {
            eprintln!("Effects skipped schema under {directory}: unreadable folder");
            continue;
        };
        for file in entries
            .iter()
            .map(walkdir::DirEntry::path)
            .filter(|file| is_schema(file))
        {
            read = true;
            match std::fs::read_to_string(file) {
                Ok(text) => collect(&text, &mut found),
                Err(error) => {
                    eprintln!("Effects skipped schema under {directory}: {error}");
                    break;
                }
            }
        }
    }
    read.then_some(found)
}

fn collect(text: &str, found: &mut HashSet<String>) {
    let plain = COMMENT.replace_all(text, "");
    for pattern in [&*LIST, &*NODE] {
        found.extend(pattern.captures_iter(&plain).map(|matched| matched[1].to_string()));
    }
    let mut fields: HashMap<&str, HashSet<&str>> = HashMap::new();
    for block in BLOCK.captures_iter(&plain) {
        let (name, body) = (
            block.get(1).expect("group").as_str(),
            block.get(2).expect("group").as_str(),
        );
        let types = fields.entry(name).or_default();
        types.extend(
            FIELD
                .captures_iter(body)
                .map(|field| field.get(1).expect("group").as_str()),
        );
    }
    let mut pending: VecDeque<String> = found.iter().cloned().collect();
    while let Some(next) = pending.pop_front() {
        for kind in fields.get(next.as_str()).into_iter().flatten() {
            if found.insert(kind.to_string()) {
                pending.push_back(kind.to_string());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::collect;
    use std::collections::HashSet;

    #[test]
    fn list_elements_and_the_types_they_reach() {
        let mut found = HashSet::new();
        let schema = "type Query { books: [Book!]! } # [Hidden]\ntype Book { author: Author\n reviews(first: Int): \
                      [Review] }\ntype Author { name: String }\ntype Edge { node: Thing }";
        collect(schema, &mut found);
        let mut sorted: Vec<_> = found.into_iter().collect();
        sorted.sort();
        assert_eq!(sorted, ["Author", "Book", "Review", "String", "Thing"]);
    }
}
