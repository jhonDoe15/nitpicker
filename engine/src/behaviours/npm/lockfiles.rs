//! The versions of a package that a lockfile of npm, pnpm, Yarn or Bun names.
use regex::Regex;
use serde_json::Value;
use std::path::Path;
use std::sync::LazyLock;

/// The project that declares the library: its folder below the lockfile (empty for the lockfile's own) and the range.
pub struct Declaring<'a> {
    pub importer: &'a str,
    pub range: &'a str,
}

pub struct Asked<'a> {
    pub library: &'a str,
    pub project: Option<Declaring<'a>>,
}

type Reader = fn(&str, &Asked) -> Vec<String>;

const READERS: [(&str, Reader); 5] = [
    ("package-lock.json", package_lock),
    ("npm-shrinkwrap.json", package_lock),
    ("pnpm-lock.yaml", pnpm_lock),
    ("yarn.lock", yarn_lock),
    ("bun.lock", bun_lock),
];
const SECTIONS: [&str; 3] = ["dependencies", "devDependencies", "optionalDependencies"];

static PLAIN_RELEASE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"^['"]?(\d+\.\d+\.\d+[^\s'":(_/]*)(?:['":(_/]|$)"#).expect("valid"));
static TRAILING_COMMA: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"("(?:[^"\\]|\\.)*")|,(\s*[\]}])"#).expect("valid"));

pub fn has_lockfile(folder: &Path) -> bool {
    READERS.iter().any(|(name, _)| folder.join(name).is_file())
}

/// The version each lockfile gives the project, or every version it names when no project is known. A project that the
/// lockfile does not list has none. An entry that is not a release of the library, such as a workspace package or a
/// replacement, is an empty text.
pub fn locked_versions(folder: &Path, asked: &Asked) -> Vec<String> {
    READERS
        .iter()
        .filter_map(|(name, read)| Some(read(&std::fs::read_to_string(folder.join(name)).ok()?, asked)))
        .flatten()
        .collect()
}

fn plain_release(version: &str) -> String {
    PLAIN_RELEASE
        .captures(version)
        .map(|found| found[1].to_string())
        .unwrap_or_default()
}

fn npm_entry(entry: &Value, library: &str) -> String {
    let text = |key: &str| entry.get(key).and_then(Value::as_str);
    if text("name").is_some_and(|name| name != library) {
        String::new()
    } else {
        plain_release(text("version").unwrap_or_default())
    }
}

/// The entries of a lockfile of version 1, where a nested copy sits in the `dependencies` of its owner.
fn nested_versions(owner: &Value, library: &str) -> Vec<String> {
    let dependencies = owner
        .get("dependencies")
        .and_then(Value::as_object)
        .into_iter()
        .flatten();
    dependencies
        .flat_map(|(name, entry)| {
            (name == library)
                .then(|| npm_entry(entry, library))
                .into_iter()
                .chain(nested_versions(entry, library))
        })
        .collect()
}

fn package_lock(text: &str, asked: &Asked) -> Vec<String> {
    let Ok(lock) = serde_json::from_str::<Value>(text) else {
        return Vec::new();
    };
    let installed = format!("node_modules/{}", asked.library);
    let packages = lock.get("packages").and_then(Value::as_object);
    let entry = match (&asked.project, packages) {
        (None, None) => return nested_versions(&lock, asked.library),
        (None, Some(packages)) => {
            let nested = format!("/{installed}");
            let copies = packages
                .iter()
                .filter(|(key, _)| **key == installed || key.ends_with(&nested));
            return copies.map(|(_, entry)| npm_entry(entry, asked.library)).collect();
        }
        (Some(project), None) => lock
            .get("dependencies")
            .filter(|_| project.importer.is_empty())
            .and_then(|entries| entries.get(asked.library)),
        (Some(project), Some(packages)) if project.importer.is_empty() || packages.contains_key(project.importer) => {
            Path::new(project.importer)
                .ancestors()
                .find_map(|folder| packages.get(&folder.join(&installed).to_string_lossy().replace('\\', "/")))
        }
        _ => None,
    };
    entry.map(|entry| npm_entry(entry, asked.library)).into_iter().collect()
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
        let rest = [key.to_string(), format!("'{key}'"), format!("\"{key}\"")]
            .iter()
            .find_map(|form| line.strip_prefix(form.as_str())?.strip_prefix(':'))?;
        Some(rest.trim())
    };
    let (at, value) = lines
        .iter()
        .enumerate()
        .filter(|(_, line)| indent_of(line) == indent)
        .find_map(|(at, line)| Some((at, value_of(line)?)))?;
    let nested = lines[at + 1..]
        .iter()
        .take_while(|line| indent_of(line) > indent)
        .copied()
        .collect();
    Some((value, nested))
}

fn pnpm_lock(text: &str, asked: &Asked) -> Vec<String> {
    let lines: Vec<&str> = text.lines().collect();
    let Some(project) = &asked.project else {
        let key = Regex::new(&format!(r"^  ['\x22]?/?{}[@/](.*)$", regex::escape(asked.library)))
            .expect("the library name is escaped");
        let packages = yaml_child(&lines, "packages")
            .map(|(_, packages)| packages)
            .unwrap_or_default();
        return packages
            .into_iter()
            .filter_map(|line| Some(plain_release(&key.captures(line)?[1])))
            .collect();
    };
    let key = if project.importer.is_empty() {
        "."
    } else {
        project.importer
    };
    let own = yaml_child(&lines, "importers")
        .and_then(|(_, importers)| yaml_child(&importers, key))
        .map(|(_, own)| own);
    let block = own
        .or_else(|| project.importer.is_empty().then_some(lines))
        .unwrap_or_default();
    let found = SECTIONS
        .iter()
        .find_map(|section| yaml_child(&yaml_child(&block, section)?.1, asked.library));
    found
        .map(|(value, nested)| plain_release(yaml_child(&nested, "version").map_or(value, |(version, _)| version)))
        .into_iter()
        .collect()
}

fn yarn_release(entry: &[&str], library: &str) -> String {
    let field = |name: &str| {
        let value = entry.iter().find_map(|line| {
            line.strip_prefix("  ")?
                .strip_prefix(name)?
                .trim_start_matches(':')
                .strip_prefix(' ')
        })?;
        Some(value.trim().trim_matches('"'))
    };
    let is_replaced = match field("resolution") {
        Some(resolution) => !resolution
            .strip_prefix(library)
            .is_some_and(|rest| rest.starts_with("@npm:") || rest.starts_with("@patch:")),
        None => field("resolved").is_some_and(|resolved| !resolved.contains(&format!("/{library}/"))),
    };
    if is_replaced {
        String::new()
    } else {
        plain_release(field("version").unwrap_or_default())
    }
}

fn yarn_lock(text: &str, asked: &Asked) -> Vec<String> {
    let lines: Vec<&str> = text
        .lines()
        .filter(|line| !line.trim().is_empty() && !line.trim_start().starts_with('#'))
        .collect();
    let is_asked = |header: &str| {
        let specifiers = header
            .trim_end()
            .trim_end_matches(':')
            .split(',')
            .map(|specifier| specifier.trim().trim_matches('"'));
        let mut ranges = specifiers.filter_map(|specifier| {
            let range = specifier
                .strip_prefix(asked.library)?
                .strip_prefix('@')?
                .trim_start_matches("npm:");
            Some(
                range
                    .strip_prefix(asked.library)
                    .and_then(|rest| rest.strip_prefix('@'))
                    .unwrap_or(range),
            )
        });
        ranges.any(|range| asked.project.as_ref().is_none_or(|project| range == project.range))
    };
    let entries = lines
        .chunk_by(|_, next| next.starts_with(' '))
        .filter(|entry| is_asked(entry[0]));
    entries.map(|entry| yarn_release(&entry[1..], asked.library)).collect()
}

fn bun_lock(text: &str, asked: &Asked) -> Vec<String> {
    let Ok(lock) = serde_json::from_str::<Value>(&TRAILING_COMMA.replace_all(text, "$1$2")) else {
        return Vec::new();
    };
    let Some(packages) = lock.get("packages").and_then(Value::as_object) else {
        return Vec::new();
    };
    let release = |entry: &Value| {
        let name = entry.get(0).and_then(Value::as_str).unwrap_or_default();
        name.strip_prefix(asked.library)
            .and_then(|rest| rest.strip_prefix('@'))
            .map(plain_release)
            .unwrap_or_default()
    };
    let Some(project) = &asked.project else {
        return packages
            .iter()
            .map(|(key, entry)| (key, release(entry)))
            .filter(|(key, found)| *key == asked.library || !found.is_empty())
            .map(|(_, found)| found)
            .collect();
    };
    let Some(workspace) = lock
        .get("workspaces")
        .and_then(|workspaces| workspaces.get(project.importer))
    else {
        return Vec::new();
    };
    let own = format!(
        "{}/{}",
        workspace.get("name").and_then(Value::as_str).unwrap_or_default(),
        asked.library
    );
    packages
        .get(&own)
        .or_else(|| packages.get(asked.library))
        .map(release)
        .into_iter()
        .collect()
}
