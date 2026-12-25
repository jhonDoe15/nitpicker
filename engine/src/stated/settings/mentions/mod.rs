mod compose;
mod settings;

use super::repository::{File, Repository};
use crate::stated::facts;
use rayon::prelude::*;
use std::collections::{HashMap, HashSet};
use std::path::Path;

const UNREAD: &[&str] = &[
    "md", "markdown", "txt", "rst", "adoc", "svg", "map", "lock", "snap", "csv", "po", "example", "png", "jpg", "jpeg",
    "gif", "webp", "avif", "ico", "woff", "woff2", "ttf", "otf", "pdf", "mp4", "webm", "zip", "gz", "wasm",
];
const SETTINGS: &[&str] = &[
    "yml",
    "yaml",
    "json",
    "jsonc",
    "json5",
    "toml",
    "tf",
    "tfvars",
    "hcl",
    "conf",
    "ini",
    "cfg",
    "properties",
    "sh",
    "bash",
    "zsh",
    "tpl",
    "html",
    "mdx",
];
const PUBLIC: &[&str] = &["NEXT_PUBLIC_", "EXPO_PUBLIC_", "REACT_APP_", "PUBLIC_", "VITE_"];
const PLATFORM: &[&str] = &[
    "node", "npm", "next", "vercel", "aws", "ci", "tz", "port", "host", "hostname", "home", "path", "http", "https",
    "no", "debug", "otel", "java", "python", "docker", "google", "azure", "github", "ssl", "uv", "force",
];
const ALIASES: &[(&str, &str)] = &[
    ("langchain", "langsmith"),
    ("genai", "gemini"),
    ("generative", "gemini"),
    ("huggingface", "hf"),
    ("lighthouse", "chrome"),
];
const MOST_AROUND: usize = 200;
const COMMON: &[&str] = &[
    "api", "app", "base", "cache", "client", "common", "config", "core", "data", "dev", "env", "internal", "js",
    "rate", "react", "run", "server", "test", "types", "web",
];

pub struct Mentions<'k> {
    files: HashMap<&'k str, Vec<String>>,
    pieces: HashSet<String>,
    libraries: HashSet<String>,
}

fn extension(path: &str) -> &str {
    let name = path.rsplit('/').next().unwrap_or(path);
    name.rsplit_once('.').map_or("", |(_, extension)| extension)
}

pub fn may_read(path: &Path) -> bool {
    let name = path.file_name().and_then(|name| name.to_str()).unwrap_or_default();
    let endings = [".d.ts", ".d.mts", ".d.cts", "package-lock.json", "pnpm-lock.yaml"];
    let declares = endings.iter().any(|ending| name.ends_with(ending));
    name.starts_with(".env") || (!declares && !UNREAD.contains(&extension(name)))
}

pub fn is_word(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

pub fn words(text: &str) -> impl Iterator<Item = (usize, &str)> {
    let bytes = text.as_bytes();
    let mut at = 0;
    std::iter::from_fn(move || {
        while at < bytes.len() && !is_word(bytes[at]) {
            at += 1;
        }
        let start = at;
        while at < bytes.len() && is_word(bytes[at]) {
            at += 1;
        }
        (at > start).then(|| (start, &text[start..at]))
    })
}

fn around(text: &str, at: usize) -> (&str, &str) {
    let mut start = text[..at]
        .rfind('\n')
        .map_or(0, |end| end + 1)
        .max(at.saturating_sub(MOST_AROUND));
    while !text.is_char_boundary(start) {
        start += 1;
    }
    let mut end = text[at..].bytes().take(MOST_AROUND).position(|byte| byte == b'\n');
    end = end.or(Some(MOST_AROUND.min(text.len() - at)));
    let mut end = at + end.unwrap_or_default();
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    (&text[start..at], &text[at..end])
}

fn piece(text: &str, at: usize, word: &str) -> Option<String> {
    let (before, after) = around(text, at);
    let after = &after[word.len().min(after.len())..];
    let written = |word: &str| {
        word.bytes()
            .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit() || byte == b'_')
            && word.bytes().any(|byte| byte.is_ascii_uppercase())
    };
    if before.contains("env_prefix") && word.ends_with('_') {
        return Some(word.to_ascii_uppercase());
    }
    let indexes = before.contains("env[") || before.contains("env as");
    let ends = word.starts_with('_') && before.ends_with(['}', '"', '\'', '`']);
    let starts = word.ends_with('_') && (after.starts_with("${") || after.starts_with(['"', '\'', '`']));
    let telling = indexes || (word.len() > 3 && !PUBLIC.contains(&word));
    ((ends || starts) && telling && written(word)).then(|| word.to_string())
}

fn is_settings(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    let extension = extension(path);
    extension.is_empty() || name.starts_with(".env") || SETTINGS.contains(&extension) || name.contains("Dockerfile")
}

fn scanned<'k>(file: &File, keys: &HashMap<&str, &'k str>, own: &HashSet<String>) -> (Vec<&'k str>, Vec<String>) {
    let settings = is_settings(&file.path);
    let pieced = !settings && !is_test_or_story(&file.path);
    let (python, composed) = (file.path.ends_with(".py"), compose::is_compose(&file.path));
    let (mut found, mut pieces) = (Vec::new(), Vec::new());
    for (at, word) in words(&file.text) {
        let key = match keys.get(word) {
            None if python => keys.get(word.to_ascii_uppercase().as_str()),
            key => key,
        };
        if let Some(key) = key {
            let reads = || {
                !settings
                    || settings::reads(&file.path, around(&file.text, at), word)
                    || (composed && compose::is_for_other_image(&file.text, at, own))
            };
            if !found.contains(key) && reads() {
                found.push(*key);
            }
        } else if pieced && word.contains('_') {
            pieces.extend(piece(&file.text, at, word));
        }
    }
    (found, pieces)
}

fn own_words(repository: &Repository) -> HashSet<String> {
    let parts = repository.own_names().flat_map(|name| name.split(['@', '/']));
    parts
        .filter(|part| !part.is_empty())
        .map(|part| part.to_ascii_lowercase().replace(['.', '-'], ""))
        .collect()
}

fn library_words(repository: &Repository) -> HashSet<String> {
    let parts = |name: &str| -> Vec<String> {
        name.split(|letter: char| !letter.is_ascii_alphanumeric())
            .map(str::to_ascii_lowercase)
            .collect()
    };
    let mut names: HashSet<String> = HashSet::new();
    let shipped = repository.libraries().map(|name| (name, true));
    for (name, shipped) in shipped.chain(repository.tools().map(|name| (name, false))) {
        match name.strip_prefix('@').and_then(|name| name.split_once('/')) {
            Some((scope, bare)) => {
                names.extend(parts(scope));
                names.extend(shipped.then(|| bare.to_ascii_lowercase()));
            }
            None => names.extend(parts(name).into_iter().take(2)),
        }
    }
    for (library, prefix) in ALIASES {
        if repository
            .libraries()
            .chain(repository.tools())
            .any(|name| name.contains(library))
        {
            names.insert((*prefix).to_string());
        }
    }
    names.retain(|name| name.len() > 1 && !COMMON.contains(&name.as_str()));
    names.extend(PLATFORM.iter().map(|name| (*name).to_string()));
    names
}

impl<'k> Mentions<'k> {
    pub fn read(repository: &Repository, keys: &HashSet<&'k str>) -> Mentions<'k> {
        let own = own_words(repository);
        let named: HashMap<&str, &'k str> = keys.iter().map(|key| (*key, *key)).collect();
        let scanned: Vec<_> = repository
            .files
            .par_iter()
            .map(|file| (file, scanned(file, &named, &own)))
            .collect();
        let mut files: HashMap<&'k str, Vec<String>> = HashMap::new();
        let mut pieces = HashSet::new();
        for (file, (found, written)) in scanned {
            for key in found {
                files.entry(key).or_default().push(file.path.clone());
            }
            pieces.extend(written);
        }
        Mentions {
            files,
            pieces,
            libraries: library_words(repository),
        }
    }

    pub fn reads(&self, schema: &str, key: &str) -> bool {
        let bare = PUBLIC.iter().find_map(|prefix| key.strip_prefix(prefix)).unwrap_or(key);
        let first = bare.split('_').next().unwrap_or(bare).to_ascii_lowercase();
        self.libraries.contains(&first)
            || (first.starts_with("pg") && first.len() > 2)
            || self
                .files
                .get(key)
                .is_some_and(|files| files.iter().any(|file| file != schema))
            || self.pieces.iter().any(|piece| {
                (piece.ends_with('_') && key.starts_with(piece.as_str()))
                    || (piece.starts_with('_') && key.ends_with(piece.as_str()))
                    || (piece.starts_with('_') && piece.ends_with('_') && key.contains(piece.as_str()))
            })
    }
}

pub fn is_test_or_story(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
    let kind = stem.rsplit_once('.').map_or("", |(_, kind)| kind);
    facts::is_test(path) || ["test", "spec", "stories"].iter().any(|end| kind.ends_with(end))
}

pub fn is_component(path: &str) -> bool {
    ["vue", "svelte", "astro", "mdx"].contains(&extension(path))
}

pub fn is_script(path: &str) -> bool {
    facts::family(path) == Some(facts::Family::Script)
}
