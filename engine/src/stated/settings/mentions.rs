use super::repository::{File, Repository};
use crate::stated::facts;
use rayon::prelude::*;
use std::collections::{HashMap, HashSet};
use std::path::Path;

const UNREAD: &[&str] = &[
    "md", "mdx", "markdown", "txt", "rst", "adoc", "svg", "map", "lock", "snap", "csv", "html", "po", "example",
    "png", "jpg", "jpeg", "gif", "webp", "avif", "ico", "woff", "woff2", "ttf", "otf", "pdf", "mp4", "webm", "zip", "gz", "wasm",
];
const SETTINGS: &[&str] = &[
    "yml", "yaml", "json", "jsonc", "json5", "toml", "tf", "tfvars", "hcl", "conf", "ini", "cfg", "properties", "sh",
    "bash", "zsh", "tpl",
];
const PUBLIC: &[&str] = &["NEXT_PUBLIC_", "EXPO_PUBLIC_", "REACT_APP_", "PUBLIC_", "VITE_"];
const PLATFORM: &[&str] = &[
    "node", "npm", "next", "vercel", "aws", "ci", "tz", "port", "host", "hostname", "home", "path", "http", "https",
    "no", "debug", "otel", "java", "python", "docker", "google", "azure",
    "github",
];
const COMMON: &[&str] = &[
    "api", "app", "base", "cache", "client", "common", "config", "core", "data", "dev", "env", "internal", "js", "rate", "react",
    "run", "server", "test", "types", "web",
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
    let declares = [".d.ts", ".d.mts", ".d.cts", "package-lock.json", "pnpm-lock.yaml"];
    let declares = name.starts_with(".env") || declares.iter().any(|ending| name.ends_with(ending));
    !declares && !UNREAD.contains(&extension(name))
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

fn line(text: &str, at: usize) -> (&str, &str) {
    let start = text[..at].rfind('\n').map_or(0, |end| end + 1);
    let end = text[at..].find('\n').map_or(text.len(), |end| at + end);
    (&text[start..at], &text[at..end])
}

fn sets(line: &str, key: &str) -> bool {
    let mut from = 0;
    while let Some(found) = line[from..].find(key) {
        let end = from + found + key.len();
        let before = line[..from + found].trim_end_matches(['"', '\'']);
        let after = line[end..].trim_start_matches(['"', '\'', ' ', '?', '+']);
        let alone = !before.ends_with(|end: char| "${._".contains(end) || end.is_ascii_alphanumeric());
        if alone && (after.starts_with(':') || after.starts_with('=')) {
            return true;
        }
        from = end;
    }
    false
}

fn reads_setting(text: &str, at: usize, key: &str) -> bool {
    let (before, rest) = line(text, at);
    if before.trim_start().starts_with('#') || sets(&format!("{before}{rest}"), key) {
        return false;
    }
    if ["secrets.", "vars.", "inputs."].iter().any(|store| before.ends_with(store)) {
        return false;
    }
    before.ends_with(['$', '{', '.', '%', '!', '#']) || before.ends_with("(\"") || before.ends_with("('")
}

fn is_piece(text: &str, at: usize, word: &str) -> bool {
    let (before, after) = (&text[..at], &text[at + word.len()..]);
    (word.starts_with('_') && before.ends_with(['}', '"', '\'', '`']))
        || (word.ends_with('_') && (after.starts_with("${") || after.starts_with(['"', '\'', '`'])))
}

fn is_settings(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    let extension = extension(path);
    extension.is_empty() || SETTINGS.contains(&extension) || name.contains("Dockerfile")
}

type Found<'t> = (Vec<&'t str>, Vec<&'t str>);

fn scanned<'t>(file: &'t File, keys: &HashSet<&str>) -> Found<'t> {
    let settings = is_settings(&file.path);
    let pieced = !settings && !is_test(&file.path);
    let (mut found, mut pieces) = (Vec::new(), Vec::new());
    for (at, word) in words(&file.text) {
        if keys.contains(word) {
            if !found.contains(&word) && (!settings || reads_setting(&file.text, at, word)) {
                found.push(word);
            }
        } else if pieced && word.len() > 3 && is_piece(&file.text, at, word) {
            let written = word.bytes().all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit() || byte == b'_');
            if written && !PUBLIC.contains(&word) && word.bytes().any(|byte| byte.is_ascii_uppercase()) {
                pieces.push(word);
            }
        }
    }
    (found, pieces)
}

fn library_words(repository: &Repository) -> HashSet<String> {
    let parts = |name: &str| -> Vec<String> {
        name.split(|letter: char| !letter.is_ascii_alphanumeric()).map(str::to_ascii_lowercase).collect()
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
    names.retain(|name| name.len() > 1 && !COMMON.contains(&name.as_str()));
    names.extend(PLATFORM.iter().map(|name| (*name).to_string()));
    names
}

impl<'k> Mentions<'k> {
    pub fn read(repository: &Repository, keys: &HashSet<&'k str>) -> Mentions<'k> {
        let scanned: Vec<_> = repository.files.par_iter().map(|file| (file, scanned(file, keys))).collect();
        let mut files: HashMap<&'k str, Vec<String>> = HashMap::new();
        let mut pieces = HashSet::new();
        for (file, (found, written)) in scanned {
            for word in found {
                if let Some(key) = keys.get(word) {
                    files.entry(*key).or_default().push(file.path.clone());
                }
            }
            pieces.extend(written.into_iter().map(str::to_string));
        }
        Mentions { files, pieces, libraries: library_words(repository) }
    }

    pub fn reads(&self, schema: &str, key: &str) -> bool {
        let bare = PUBLIC.iter().find_map(|prefix| key.strip_prefix(prefix)).unwrap_or(key);
        let first = bare.split('_').next().unwrap_or(bare).to_ascii_lowercase();
        self.libraries.contains(&first)
            || self.files.get(key).is_some_and(|files| files.iter().any(|file| file != schema))
            || self.pieces.iter().any(|piece| {
                (piece.ends_with('_') && key.starts_with(piece.as_str()))
                    || (piece.starts_with('_') && key.ends_with(piece.as_str()))
            })
    }
}

pub fn is_test(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
    let kind = stem.rsplit_once('.').map_or("", |(_, kind)| kind);
    facts::is_test(path) || ["test", "spec", "stories"].iter().any(|end| kind.ends_with(end))
}

pub fn is_component(path: &str) -> bool {
    ["vue", "svelte", "astro"].contains(&extension(path))
}

pub fn is_script(path: &str) -> bool {
    facts::family(path) == Some(facts::Family::Script)
}
