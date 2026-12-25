//! Bare module names: first the tsconfig path mapping the way tsconfig-paths-webpack-plugin applies it (the first
//! existing candidate is handed back to enhanced-resolve, and only that one), then `node_modules` and
//! `node_modules/@types` in the issuer folder and each folder above it.
use super::{Mapping, Resolver, Step, normalized, with_extension};
use serde_json::Value;
use std::path::{Path, PathBuf};

const MODULE_FOLDERS: [&str; 2] = ["node_modules", "node_modules/@types"];

/// `matchStar` of tsconfig-paths, including its slice that keeps the pattern's suffix in the match. It counts as
/// JavaScript does, in UTF-16 units.
fn match_star(pattern: &str, search: &str) -> Option<String> {
    let units: Vec<u16> = search.encode_utf16().collect();
    if units.len() < pattern.encode_utf16().count() {
        return None;
    }
    if pattern == "*" {
        return Some(search.to_string());
    }
    let (prefix, suffix) = pattern.split_once('*')?;
    if !search.starts_with(prefix) || !search.ends_with(suffix) {
        return None;
    }
    let start = prefix.encode_utf16().count();
    let end = (start + units.len() - suffix.encode_utf16().count()).min(units.len());
    Some(String::from_utf16_lossy(&units[start..end]))
}

/// `removeExtension` of tsconfig-paths: everything before the last dot, or the whole path when that is empty.
fn without_extension(path: &str) -> String {
    match path.rfind('.') {
        Some(0) | None => path.to_string(),
        Some(dot) => path[..dot].to_string(),
    }
}

fn main_field(description: &Path) -> Option<String> {
    let text = crate::engine::encoding::read_typescript(description).ok()?;
    let value: Value = serde_json::from_str(&text).ok()?;
    value.get("main")?.as_str().map(str::to_string)
}

/// `moduleName` and the rest of the request, split the way `JoinRequestPartPlugin` splits it.
fn split(name: &str) -> (&str, Option<&str>) {
    let first = name.find('/');
    let cut = match first {
        Some(at) if name.starts_with('@') => name[at + 1..].find('/').map(|next| at + 1 + next),
        other => other,
    };
    match cut {
        Some(at) => (&name[..at], Some(&name[at..])),
        None => (name, None),
    }
}

impl Resolver {
    pub(super) fn module(&self, dir: &Path, name: &str, mapping: &[Mapping]) -> Step {
        if let Some(candidate) = self.mapped(mapping, name, true)? {
            if self.mapped(mapping, candidate.to_str().ok_or(())?, false)?.is_some() {
                return Err(());
            }
            if let Some(found) = self.file_or_directory(&normalized(&candidate), None, 0)? {
                return Ok(Some(found));
            }
        }
        for folder in dir.ancestors() {
            for modules in MODULE_FOLDERS {
                let address = folder.join(modules);
                if address.is_dir() {
                    if let Some(found) = self.in_module_folder(&address, name)? {
                        return Ok(Some(found));
                    }
                }
            }
        }
        Ok(None)
    }

    fn in_module_folder(&self, address: &Path, name: &str) -> Step {
        let (module, rest) = split(name);
        let package = normalized(&address.join(module));
        if rest.is_none() {
            if let Some(found) = self.as_file(&package)? {
                return Ok(Some(found));
            }
        }
        if !package.is_dir() {
            return Ok(None);
        }
        if !self.described(&package) {
            return Err(());
        }
        let target = match rest {
            Some(rest) => normalized(&package.join(format!(".{rest}"))),
            None => package,
        };
        self.file_or_directory(&target, None, 0)
    }

    /// The path tsconfig-paths hands back for `name`: the first candidate that exists, without its extension. The
    /// plugin sees its own answer again as an absolute name; `lexical` is off for that pass, where the file system
    /// folds the doubled slash of `<baseUrl>//<answer>` itself.
    fn mapped(&self, mapping: &[Mapping], name: &str, lexical: bool) -> Step {
        if !name.is_ascii() || mapping.iter().any(|entry| !entry.pattern.is_ascii()) {
            return Err(());
        }
        for entry in mapping {
            let star = if entry.pattern == name {
                Some(String::new())
            } else {
                match_star(&entry.pattern, name)
            };
            let Some(star) = star else { continue };
            if star.contains('$') {
                return Err(());
            }
            for pattern in &entry.paths {
                if pattern.contains(['?', '\0']) {
                    return Err(());
                }
                let physical = pattern.replacen('*', &star, 1);
                if lexical && normalized(Path::new(&physical)).to_str() != Some(physical.as_str()) {
                    return Err(());
                }
                if let Some(found) = self.first_candidate(&physical)? {
                    return Ok(Some(found));
                }
            }
        }
        Ok(None)
    }

    fn first_candidate(&self, physical: &str) -> Step {
        let base = Path::new(physical);
        if base.is_file() {
            return Ok(Some(base.to_path_buf()));
        }
        for extension in &self.extensions {
            let file = with_extension(base, extension);
            if file.is_file() {
                return Ok(Some(PathBuf::from(without_extension(file.to_str().ok_or(())?))));
            }
        }
        if let Some(main) = main_field(&base.join("package.json")) {
            if main.contains(['?', '\0']) {
                return Err(());
            }
            let file = normalized(Path::new(&format!("{physical}/{main}")));
            if file.is_file() {
                return Ok(Some(file));
            }
        }
        let index = base.join("index");
        let indexed = self
            .extensions
            .iter()
            .any(|extension| with_extension(&index, extension).is_file());
        Ok(indexed.then(|| base.to_path_buf()))
    }
}

#[cfg(test)]
pub(super) fn split_for_tests(name: &str) -> (&str, Option<&str>) {
    split(name)
}

#[cfg(test)]
pub(super) fn match_star_for_tests(pattern: &str, search: &str) -> Option<String> {
    match_star(pattern, search)
}
