//! The settings files a test may read: the `application*` files, key by key, and the text of every other place that
//! may set a key as well.
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use yaml_rust2::{Yaml, YamlLoader};

const BUILD_FILES: [&str; 7] = [
    "pom.xml",
    "build.gradle",
    "build.gradle.kts",
    "gradle.properties",
    "settings.gradle",
    "settings.gradle.kts",
    ".env",
];
/// The folders beside a build file that hold more of the build.
const BUILD_FOLDERS: [&str; 2] = ["gradle", "buildSrc"];
const BUILD_PARTS: [&str; 4] = ["gradle", "kts", "groovy", "properties"];
const SETTINGS: [&str; 4] = ["yml", "yaml", "properties", "factories"];
const MAX_PARENTS: usize = 6;

/// One name for every way Spring lets a key be written: `delay-ms`, `delayMs`, `DELAY_MS`.
pub fn squashed(key: &str) -> String {
    key.chars()
        .filter(|letter| !matches!(letter, '-' | '_' | '.'))
        .flat_map(char::to_lowercase)
        .collect()
}

/// The part of a source path up to its source set: `app/src/main` of `app/src/main/java/shop/App.java`.
pub fn source_set(path: &str) -> Option<&str> {
    let in_a_set = |end: &usize| {
        let mut folders = path[..*end].rsplit('/');
        folders.next().is_some_and(|set| !set.is_empty()) && folders.next() == Some("src")
    };
    path.match_indices("/java/")
        .map(|(end, _)| end)
        .filter(in_a_set)
        .last()
        .map(|end| &path[..end])
}

/// The folder that holds `src/`.
pub fn module(path: &str) -> Option<PathBuf> {
    let folder = Path::new(source_set(path)?).parent()?.parent()?;
    Some(if folder.as_os_str().is_empty() {
        PathBuf::from(".")
    } else {
        folder.to_path_buf()
    })
}

#[derive(Default)]
pub struct Files {
    pub values: HashMap<String, Vec<String>>,
    /// Whether a test file of the same name hides the main one, so that a key may fall back to its default.
    pub hidden: bool,
    /// Whether a file could not be read as Spring reads it.
    pub unclear: bool,
    /// Every other text that may set a key, squashed.
    pub others: Vec<String>,
}

impl Files {
    /// Reads the settings of the modules that hold the given source files.
    pub fn of(modules: &[PathBuf], test_set: &str, every: &[PathBuf]) -> Files {
        let mut files = Files::default();
        let mut names: Vec<(String, bool)> = Vec::new();
        for module in modules {
            for (set, main) in [(module.join("src/main"), true), (PathBuf::from(test_set), false)] {
                files.read_set(&set.join("resources"), main, &mut names);
            }
            files.read_others(module, test_set);
        }
        for module in every.iter().filter(|module| !modules.contains(module)) {
            for set in listed(&module.join("src")) {
                files.add_texts(&below(&set.join("resources"), &SETTINGS));
            }
        }
        files
    }

    fn read_set(&mut self, resources: &Path, main: bool, names: &mut Vec<(String, bool)>) {
        for path in below(resources, &SETTINGS) {
            let Ok(text) = std::fs::read_to_string(&path) else {
                continue;
            };
            let name = path
                .file_name()
                .map_or_default(|name| name.to_string_lossy().into_owned());
            let near = path
                .parent()
                .is_some_and(|folder| folder == resources || folder == resources.join("config"));
            if !near || !name.starts_with("application") {
                let runs_code = text.contains("Initializer") || text.contains("EnvironmentPostProcessor");
                self.unclear |= name.ends_with(".factories") && runs_code;
                self.others.push(keys_of(&path, &text));
                continue;
            }
            self.hidden |= names.iter().any(|(other, of_main)| *other == name && *of_main != main);
            self.read(&text, name.ends_with(".properties"));
            names.push((name, main));
        }
    }

    pub fn read(&mut self, text: &str, properties: bool) {
        let mut found = Vec::new();
        if properties {
            found = read_properties(text);
        } else if let Some(documents) = read_yaml(text) {
            for document in &documents {
                flatten("", document, &mut found);
            }
        } else {
            self.unclear = true;
        }
        for (key, value) in found {
            self.values.entry(key).or_default().push(value);
        }
    }

    /// The build files up to the root of the project, and the settings files outside the source sets.
    fn read_others(&mut self, module: &Path, test_set: &str) {
        let is_project = |folder: &&Path| BUILD_FILES.iter().any(|name| folder.join(name).exists());
        let absolute = std::fs::canonicalize(module).unwrap_or_else(|_| module.to_path_buf());
        let folders: Vec<&Path> = absolute.ancestors().take(MAX_PARENTS).collect();
        let root = folders.iter().rposition(is_project).map_or(0, |last| last + 1);
        for folder in &folders[..root] {
            let texts = BUILD_FILES
                .iter()
                .filter_map(|name| std::fs::read_to_string(folder.join(name)).ok());
            self.others.extend(texts.map(|text| squashed(&text)));
            for part in BUILD_FOLDERS {
                self.add_texts(&below(&folder.join(part), &BUILD_PARTS));
            }
        }
        let known = [module.join("src/main"), PathBuf::from(test_set)];
        for set in listed(&module.join("src"))
            .into_iter()
            .filter(|set| !known.contains(set))
        {
            self.add_texts(&below(&set.join("resources"), &SETTINGS));
        }
        let beside = listed(module)
            .into_iter()
            .filter(|path| path.is_file() && ends_with(path, &SETTINGS))
            .collect::<Vec<_>>();
        self.add_texts(&beside);
        self.add_texts(&below(&module.join("config"), &SETTINGS));
    }

    fn add_texts(&mut self, paths: &[PathBuf]) {
        let texts = paths
            .iter()
            .filter_map(|path| Some(keys_of(path, &std::fs::read_to_string(path).ok()?)));
        self.others.extend(texts);
    }
}

/// A settings file as a text in which each of its keys can be found, squashed.
fn keys_of(path: &Path, text: &str) -> String {
    let mut keys = squashed(text);
    if ends_with(path, &["yml", "yaml"]) {
        let mut found = Vec::new();
        read_yaml(text)
            .iter()
            .flatten()
            .for_each(|document| flatten("", document, &mut found));
        for (key, _) in found {
            keys.push('\n');
            keys.push_str(&key);
        }
    }
    keys
}

fn ends_with(path: &Path, endings: &[&str]) -> bool {
    path.extension()
        .and_then(|end| end.to_str())
        .is_some_and(|end| endings.contains(&end))
}

fn listed(folder: &Path) -> Vec<PathBuf> {
    let entries = std::fs::read_dir(folder).into_iter().flatten().flatten();
    let mut paths: Vec<PathBuf> = entries.map(|entry| entry.path()).collect();
    paths.sort();
    paths
}

/// The files of a folder and its subfolders with one of the endings.
fn below(folder: &Path, endings: &[&str]) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut pending = vec![folder.to_path_buf()];
    while let Some(folder) = pending.pop() {
        for path in listed(&folder) {
            if path.is_dir() {
                pending.push(path);
            } else if ends_with(&path, endings) {
                found.push(path);
            }
        }
    }
    found
}

fn read_properties(text: &str) -> Vec<(String, String)> {
    let lines = text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with(['#', '!']));
    let pair = |line: &str| {
        let end = line.find(['=', ':', ' ', '\t']).unwrap_or(line.len());
        let value = line[end..].trim_start().trim_start_matches(['=', ':']).trim();
        (squashed(&line[..end]), value.to_string())
    };
    lines.map(pair).collect()
}

/// The documents of a YAML file; a build's own `@placeholder@` stands for some text.
fn read_yaml(text: &str) -> Option<Vec<Yaml>> {
    YamlLoader::load_from_str(text)
        .or_else(|_| YamlLoader::load_from_str(&text.replace('@', "x")))
        .ok()
}

fn flatten(path: &str, value: &Yaml, found: &mut Vec<(String, String)>) {
    let text = match value {
        Yaml::Hash(entries) => {
            for (key, inner) in entries {
                let key = key
                    .as_str()
                    .map(str::to_string)
                    .or_else(|| key.as_i64().map(|key| key.to_string()));
                flatten(
                    &format!("{path}{}", squashed(&key.unwrap_or_default().replace(['[', ']'], ""))),
                    inner,
                    found,
                );
            }
            return;
        }
        Yaml::String(text) | Yaml::Real(text) => text.clone(),
        Yaml::Integer(number) => number.to_string(),
        Yaml::Boolean(on) => on.to_string(),
        _ => String::new(),
    };
    found.push((path.to_string(), text));
}
