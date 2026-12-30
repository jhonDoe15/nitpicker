//! The packages that the project itself holds, for an import such as `@shop/db` whose package is not installed or
//! leads to a build that is not there.
use serde_json::Value as Json;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

const ENDINGS: [&str; 8] = ["", ".ts", ".tsx", ".mts", ".js", ".mjs", "/index.ts", "/index.js"];
const ENTRIES: [&str; 5] = ["source", "types", "module", "main", "browser"];

#[derive(Default)]
pub struct Workspace {
    folders: HashMap<String, Option<PathBuf>>,
}

fn manifest(folder: &Path) -> Option<Json> {
    serde_json::from_str(&std::fs::read_to_string(folder.join("package.json")).ok()?).ok()
}

/// Every path that an entry of `exports` gives, whatever its condition.
fn texts(entry: &Json, found: &mut Vec<String>) {
    match entry {
        Json::String(text) => found.push(text.clone()),
        Json::Object(conditions) => conditions.values().for_each(|inner| texts(inner, found)),
        Json::Array(options) => options.iter().for_each(|inner| texts(inner, found)),
        _ => {}
    }
}

/// The source that a built file comes from: `src/db.ts` for `dist/db.js`.
fn sources(target: &str) -> Vec<String> {
    let plain = target.trim_start_matches("./");
    let ending = [".d.ts", ".d.mts", ".js", ".mjs", ".cjs"]
        .into_iter()
        .find(|ending| plain.ends_with(ending));
    let stem = ending.map_or(plain, |ending| &plain[..plain.len() - ending.len()]);
    let built = ["dist/", "build/", "lib/", "out/"]
        .into_iter()
        .find_map(|folder| stem.strip_prefix(folder));
    let own = (ending.is_none() || !plain.contains(".d.")).then(|| plain.to_string());
    own.into_iter()
        .chain(built.map(|name| format!("src/{name}")))
        .chain([stem.to_string()])
        .collect()
}

fn readable(folder: &Path, target: &str) -> Option<PathBuf> {
    let paths = ENDINGS.iter().map(|ending| folder.join(format!("{target}{ending}")));
    paths
        .filter(|path| !path.to_string_lossy().contains(".d."))
        .find(|path| path.is_file())
}

impl Workspace {
    pub fn of(files: &[PathBuf]) -> Workspace {
        let mut folders: HashSet<&Path> = HashSet::new();
        for file in files {
            // The folders above one that is known are known too.
            let _ = file
                .ancestors()
                .skip(1)
                .take_while(|folder| folders.insert(*folder))
                .count();
        }
        let mut found = Workspace::default();
        for folder in folders {
            let name = manifest(folder).and_then(|manifest| manifest.get("name")?.as_str().map(str::to_string));
            if let Some(name) = name {
                let is_first = !found.folders.contains_key(&name);
                found.folders.insert(name, is_first.then(|| folder.to_path_buf()));
            }
        }
        found
    }

    /// The file that `specifier` names. A name that two packages have says nothing.
    pub fn file(&self, specifier: &str) -> Option<PathBuf> {
        let depth = if specifier.starts_with('@') { 2 } else { 1 };
        let end = specifier
            .match_indices('/')
            .nth(depth - 1)
            .map_or(specifier.len(), |(end, _)| end);
        let (name, inner) = (&specifier[..end], specifier[end..].trim_start_matches('/'));
        let folder = self.folders.get(name)?.as_ref()?;
        let manifest = manifest(folder)?;
        let key = if inner.is_empty() {
            ".".to_string()
        } else {
            format!("./{inner}")
        };
        let mut targets = Vec::new();
        match manifest.get("exports") {
            Some(Json::Object(exports)) if exports.keys().any(|key| key.starts_with('.')) => {
                exports
                    .get(&key)
                    .into_iter()
                    .for_each(|entry| texts(entry, &mut targets));
            }
            Some(exports) if inner.is_empty() => texts(exports, &mut targets),
            _ => {}
        }
        if inner.is_empty() {
            targets.extend(
                ENTRIES
                    .iter()
                    .filter_map(|entry| manifest.get(entry)?.as_str().map(str::to_string)),
            );
            targets.extend(["src/index".to_string(), "index".to_string()]);
        } else {
            targets.extend([inner.to_string(), format!("src/{inner}")]);
        }
        targets
            .iter()
            .flat_map(|target| sources(target))
            .find_map(|target| readable(folder, &target))
    }
}
