//! `grammar-fields`: the field names a tree-sitter grammar defines, read from `src/node-types.json` of its package
//! (and of the grammars it bundles) in the nearest `node_modules` that has it, and the grammar packages the nearest
//! package.json depends on.
use super::json::{Json, parse};
use regex::Regex;
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

#[derive(Default)]
pub struct GrammarFields {
    pub all: HashSet<String>,
    pub by_type: HashMap<String, HashSet<String>>,
}

const DEPENDENCY_SECTIONS: [&str; 3] = ["dependencies", "devDependencies", "optionalDependencies"];

static GRAMMAR_PACKAGE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?:^|/)tree-sitter-[0-9A-Za-z_-]+$").expect("pattern"));

/// `path.join` and `path.resolve` without the working directory: segments joined with `/`, `.` and `..` resolved.
pub fn normalized(path: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            _ => parts.push(part),
        }
    }
    format!("/{}", parts.join("/"))
}

/// `ancestorDirectories`: the directory and each folder above it.
pub fn ancestor_directories(directory: &str) -> Vec<String> {
    let mut found = vec![directory.to_string()];
    while let Some(parent) = found.last().and_then(|last| {
        last.rfind('/').map(|slash| {
            if slash == 0 {
                "/".to_string()
            } else {
                last[..slash].to_string()
            }
        })
    }) {
        if found.last().is_some_and(|last| *last == parent) {
            break;
        }
        found.push(parent);
    }
    found
}

/// `parsedFile`: the JSON of a file, `None` when it cannot be read or parsed.
fn parsed_file(file: &str) -> Option<Json> {
    let bytes = std::fs::read(file).ok()?;
    parse(&crate::engine::encoding::typescript_lossy(&bytes))
}

fn parse_node_types(file: &str) -> Option<GrammarFields> {
    let Json::List(entries) = parsed_file(file)? else {
        return None;
    };
    let mut fields = GrammarFields::default();
    for entry in &entries {
        let names = entry.field("fields").map(Json::keys).unwrap_or_default();
        fields.all.extend(names.iter().cloned());
        if let Some(Json::Text(kind)) = entry.field("type") {
            fields.by_type.entry(kind.clone()).or_default().extend(names);
        }
    }
    Some(fields)
}

fn node_type_files(package: &str) -> Vec<String> {
    let Ok(listing) = std::fs::read_dir(package) else {
        return Vec::new();
    };
    let names: Vec<String> = listing
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|name| name != "node_modules" && name != "src")
        .collect();
    let own = format!("{package}/src/node-types.json");
    std::iter::once(own)
        .chain(names.iter().map(|name| format!("{package}/{name}/src/node-types.json")))
        .filter(|file| std::path::Path::new(file).exists())
        .collect()
}

fn load_fields(package: &str) -> Option<GrammarFields> {
    let parsed: Vec<GrammarFields> = node_type_files(package)
        .iter()
        .filter_map(|file| parse_node_types(file))
        .collect();
    if parsed.is_empty() {
        return None;
    }
    let mut merged = GrammarFields::default();
    for part in parsed {
        merged.all.extend(part.all);
        for (kind, fields) in part.by_type {
            merged.by_type.entry(kind).or_default().extend(fields);
        }
    }
    Some(merged)
}

/// `grammarFieldsOf`: the fields of the grammar package in the nearest `node_modules` that has its node types.
pub fn grammar_fields_of(directory: &str, package: &str) -> Option<GrammarFields> {
    ancestor_directories(directory)
        .iter()
        .find_map(|base| load_fields(&normalized(&format!("{base}/node_modules/{package}"))))
}

fn packages_of_manifest(file: &str) -> Option<Vec<String>> {
    let Some(manifest) = parsed_file(file) else {
        return Some(Vec::new());
    };
    let names = DEPENDENCY_SECTIONS
        .iter()
        .flat_map(|section| manifest.field(section).map(Json::keys).unwrap_or_default());
    let grammars: Vec<String> = names.filter(|name| GRAMMAR_PACKAGE.is_match(name)).collect();
    (!grammars.is_empty()).then_some(grammars)
}

/// `projectGrammarPackages`: the grammar packages of the nearest package.json that depends on any.
pub fn project_grammar_packages(directory: &str) -> Vec<String> {
    for base in ancestor_directories(directory) {
        let file = normalized(&format!("{base}/package.json"));
        if std::path::Path::new(&file).exists()
            && let Some(grammars) = packages_of_manifest(&file)
        {
            return grammars;
        }
    }
    Vec::new()
}
