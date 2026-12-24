//! The versions of a package that a lockfile of npm, pnpm, Yarn or Bun names.
use regex::Regex;
use serde_json::Value;
use std::path::Path;

/// The package that asks: its folder below the lockfile (empty for the lockfile's own) and the range it declares.
pub struct Asked<'a> {
    pub library: &'a str,
    pub importer: Option<&'a str>,
    pub declared: Option<&'a str>,
}

type Reader = fn(&str, &Asked) -> Vec<String>;

const READERS: [(&str, Reader); 5] =
    [("package-lock.json", package_lock), ("npm-shrinkwrap.json", package_lock), ("pnpm-lock.yaml", pnpm_lock), ("yarn.lock", yarn_lock), ("bun.lock", bun_lock)];
const RELEASE: &str = r"(\d+\.\d+\.\d+[^\s'\x22:(_]*)";
const SECTIONS: [&str; 3] = ["dependencies", "devDependencies", "optionalDependencies"];

pub fn has_lockfile(folder: &Path) -> bool {
    READERS.iter().any(|(name, _)| folder.join(name).is_file())
}

/// The version the asking package gets, or every version in the lockfile when that cannot be told.
pub fn locked_versions(folder: &Path, asked: &Asked) -> Vec<String> {
    let read = |(name, reader): (&str, Reader)| std::fs::read_to_string(folder.join(name)).ok().map(|text| reader(&text, asked));
    READERS.into_iter().filter_map(read).find(|versions| !versions.is_empty()).unwrap_or_default()
}

fn every_match(pattern: &str, text: &str) -> Vec<String> {
    let pattern = Regex::new(pattern).expect("the library name is escaped");
    pattern.captures_iter(text).map(|found| found[1].to_string()).collect()
}

fn entry_version(entry: &Value, library: &str) -> Option<String> {
    let renamed = entry.get("name").and_then(Value::as_str).is_some_and(|name| name != library);
    entry.get("version").and_then(Value::as_str).filter(|_| !renamed).map(str::to_string)
}

/// The entries of a lockfile of version 1, where a nested copy sits in the `dependencies` of its owner.
fn nested_versions(lock: &Value, library: &str, found: &mut Vec<String>) {
    for (name, entry) in lock.get("dependencies").and_then(Value::as_object).into_iter().flatten() {
        found.extend(entry_version(entry, library).filter(|_| name == library));
        nested_versions(entry, library, found);
    }
}

fn package_lock(text: &str, asked: &Asked) -> Vec<String> {
    let Ok(lock) = serde_json::from_str::<Value>(text) else { return Vec::new() };
    let installed = format!("node_modules/{}", asked.library);
    let Some(packages) = lock.get("packages").and_then(Value::as_object) else {
        let own = asked.importer.and_then(|_| lock.get("dependencies")?.get(asked.library));
        let mut found: Vec<String> = own.and_then(|entry| entry_version(entry, asked.library)).into_iter().collect();
        if found.is_empty() {
            nested_versions(&lock, asked.library, &mut found);
        }
        return found;
    };
    let folders = asked.importer.into_iter().flat_map(|importer| Path::new(importer).ancestors());
    let mut own = folders.filter_map(|folder| packages.get(&folder.join(&installed).to_string_lossy().replace('\\', "/")));
    if let Some(entry) = own.next() {
        return entry_version(entry, asked.library).into_iter().collect();
    }
    let nested = format!("/{installed}");
    packages.iter().filter(|(key, _)| **key == installed || key.ends_with(&nested)).filter_map(|(_, entry)| entry_version(entry, asked.library)).collect()
}

fn indent_of(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

/// The value and the nested lines of a key directly inside a block of YAML.
fn yaml_child<'t>(block: &[&'t str], key: &str) -> Option<(&'t str, Vec<&'t str>)> {
    let content = |line: &&&str| !line.trim().is_empty() && !line.trim_start().starts_with('#');
    let lines: Vec<&str> = block.iter().filter(content).copied().collect();
    let indent = indent_of(lines.first()?);
    let value_of = |line: &'t str| {
        let line = line.trim();
        let rest = [key.to_string(), format!("'{key}'"), format!("\"{key}\"")].iter().find_map(|form| line.strip_prefix(form.as_str())?.strip_prefix(':'))?;
        Some(rest.trim())
    };
    let (at, value) = lines.iter().enumerate().filter(|(_, line)| indent_of(line) == indent).find_map(|(at, line)| Some((at, value_of(line)?)))?;
    let nested = lines[at + 1..].iter().take_while(|line| indent_of(line) > indent).copied().collect();
    Some((value, nested))
}

fn pnpm_importer(lines: &[&str], asked: &Asked) -> Option<String> {
    let importer = asked.importer?;
    let key = if importer.is_empty() { "." } else { importer };
    let own = yaml_child(lines, "importers").and_then(|(_, importers)| yaml_child(&importers, key)).map(|(_, own)| own);
    let block = own.or_else(|| importer.is_empty().then(|| lines.to_vec()))?;
    let (value, nested) = SECTIONS.iter().find_map(|section| yaml_child(&yaml_child(&block, section)?.1, asked.library))?;
    let version = yaml_child(&nested, "version").map_or(value, |(version, _)| version);
    every_match(&format!(r"^['\x22]?{RELEASE}"), version).pop()
}

fn pnpm_lock(text: &str, asked: &Asked) -> Vec<String> {
    let lines: Vec<&str> = text.lines().collect();
    if let Some(version) = pnpm_importer(&lines, asked) {
        return vec![version];
    }
    every_match(&format!(r"(?m)^  ['\x22]?/?{}[@/]{RELEASE}", regex::escape(asked.library)), text)
}

fn yarn_lock(text: &str, asked: &Asked) -> Vec<String> {
    let mut found = Vec::new();
    let mut matches = None;
    for line in text.lines().filter(|line| !line.starts_with('#')) {
        if indent_of(line) == 0 {
            let specifiers = line.trim_end().trim_end_matches(':').split(',').map(|specifier| specifier.trim().trim_matches('"'));
            let ranges: Vec<&str> = specifiers.filter_map(|specifier| specifier.trim_matches('"').strip_prefix(asked.library)?.strip_prefix('@')).map(|range| range.trim_start_matches("npm:")).collect();
            matches = (!ranges.is_empty()).then(|| asked.declared.is_some_and(|declared| ranges.contains(&declared)));
        } else if let (Some(own), Some(version)) = (matches, line.strip_prefix("  version")) {
            let version = version.trim_start_matches(':').trim().trim_matches('"').to_string();
            if own {
                return vec![version];
            }
            found.push(version);
        }
    }
    found
}

fn bun_lock(text: &str, asked: &Asked) -> Vec<String> {
    every_match(&format!(r"\[\s*\x22{}@{RELEASE}\x22", regex::escape(asked.library)), text)
}
