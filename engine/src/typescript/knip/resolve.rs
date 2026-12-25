//! The file a module name stands for as knip resolves it (`resolve-module-names.ts`), which every knip check of the
//! engine follows. It differs from the compiler's resolution that the other rules use: JavaScript files come before
//! TypeScript files, `.mjs` and `.cjs` are found without their extension, the `paths` of the workspace's
//! `tsconfig.json` hold in every file, a `jsconfig.json` is not read, and a name is cut at its query.
use super::configs::strip_json_comments;
use super::files::paths;
use super::follow::handle::{self, package_name};
use super::unused_files::{EXTENSIONS, Hand, hand};
use crate::typescript::resolve::{is_builtin, mapped_paths};
use serde_json::Value;
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[cfg(test)]
mod tests;

/// What a module name stands for, as `addImport` of `get-imports-and-exports.ts` tells apart.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Found {
    Builtin,
    /// A file outside `node_modules`: `imports.internal`.
    File(PathBuf),
    /// A file of an installed package: `imports.external`.
    Package(PathBuf),
    Nothing,
    /// A name that knip looks up in the `exports` or `imports` of the workspace's own manifest.
    Unsure,
}

impl Found {
    pub(super) fn file(self) -> Option<PathBuf> {
        if let Found::File(file) = self { Some(file) } else { None }
    }
}

/// One entry of `compilePathMappings`: what stands before the `*` of a `paths` key, and the paths it maps to.
struct Mapping {
    prefix: String,
    wildcard: bool,
    values: Vec<String>,
}

pub(super) struct Resolver {
    cwd: String,
    mappings: Vec<Mapping>,
    /// `srcDir` of `tsconfigSourceMap`, for a workspace with a `tsconfig.json`.
    sources: Option<String>,
    name: Option<String>,
    has_exports: bool,
    has_imports: bool,
    known: RefCell<HashMap<(PathBuf, String), Found>>,
}

impl Resolver {
    /// `cwd` is the real path of the workspace. A `tsconfig.json` that may map output to source folders, or take
    /// settings from another file, goes back to knip.
    pub(super) fn new(cwd: &str, manifest: &Value) -> Result<Resolver, Hand> {
        let tsconfig = Path::new(cwd).join("tsconfig.json");
        let mut mappings = Vec::new();
        let mut sources = None;
        if tsconfig.exists() {
            let text = crate::engine::encoding::read_typescript(&tsconfig).unwrap_or_default();
            let elsewhere = ["outDir", "rootDir", "extends", "references", "${"];
            if text.is_empty() || elsewhere.iter().any(|setting| text.contains(setting)) {
                return hand("tsconfig that may map output folders to sources");
            }
            // knip's parser drops a config that is not JSON with comments and trailing commas.
            let plain = strip_json_comments(text.trim_start_matches('\u{feff}'));
            if serde_json::from_str::<Value>(&plain).is_err() {
                return hand("tsconfig that is not JSON with comments");
            }
            let Some(found) = mapped_paths(&tsconfig) else {
                return hand("tsconfig unreadable");
            };
            mappings = found.into_iter().map(|(key, values)| mapping(&key, values)).collect();
            let src = paths::join(cwd, "src");
            sources = Some(if Path::new(&src).is_dir() { src } else { cwd.to_string() });
        }
        let has = |field: &str| manifest.get(field).is_some_and(|value| !value.is_null());
        Ok(Resolver {
            cwd: cwd.to_string(),
            mappings,
            sources,
            name: manifest.get("name").and_then(Value::as_str).map(str::to_string),
            has_exports: has("exports"),
            has_imports: has("imports"),
            known: RefCell::default(),
        })
    }

    /// `resolveModuleName` for `raw` written in the file `containing`.
    pub(super) fn resolve(&self, raw: &str, containing: &Path) -> Found {
        if is_builtin(raw) {
            return Found::Builtin;
        }
        let key = (
            containing.parent().map(Path::to_path_buf).unwrap_or_default(),
            raw.to_string(),
        );
        if let Some(found) = self.known.borrow().get(&key) {
            return found.clone();
        }
        let found = self.uncached(sanitized(raw), &containing.to_string_lossy());
        self.known.borrow_mut().insert(key, found.clone());
        found
    }

    /// `resolveModuleNameUncached`.
    fn uncached(&self, specifier: &str, containing: &str) -> Found {
        if is_builtin(specifier) {
            return Found::Nothing;
        }
        if let Some(path) = handle::resolve(specifier, containing).or_else(|| self.mapped(specifier, containing)) {
            let path = self.source_of(&path).unwrap_or(path);
            let is_package = path.contains("node_modules");
            return if is_package {
                Found::Package(path.into())
            } else {
                Found::File(path.into())
            };
        }
        let is_own = package_name(specifier).is_some_and(|name| self.name.as_deref() == Some(name));
        if (is_own && self.has_exports) || (specifier.starts_with('#') && self.has_imports) {
            return Found::Unsure;
        }
        let candidate = match specifier.starts_with('/') {
            true => specifier.to_string(),
            false => paths::join(&paths::dirname(containing), specifier),
        };
        if Path::new(&candidate).exists() {
            Found::File(candidate.into())
        } else {
            Found::Nothing
        }
    }

    fn mapped(&self, specifier: &str, containing: &str) -> Option<String> {
        if !containing
            .strip_prefix(&self.cwd)
            .is_some_and(|rest| rest.starts_with('/'))
        {
            return None;
        }
        self.mappings.iter().find_map(|mapping| {
            let captured = match specifier.strip_prefix(mapping.prefix.as_str())? {
                rest if mapping.wildcard => rest,
                "" => "",
                _ => return None,
            };
            mapping
                .values
                .iter()
                .find_map(|value| handle::resolve(&value.replacen('*', captured, 1), containing))
        })
    }

    /// `getModuleSourcePathHandler` for a `tsconfig.json` without output folders: another file of the same name,
    /// JavaScript first, stands for a file that is no TypeScript source.
    fn source_of(&self, path: &str) -> Option<String> {
        let sources = self.sources.as_deref()?;
        let is_declaration = [".d.ts", ".d.mts", ".d.cts"]
            .iter()
            .any(|ending| path.ends_with(ending));
        let is_typescript = [".ts", ".tsx", ".mts", ".cts", ".mtsx", ".ctsx"]
            .iter()
            .any(|end| path.ends_with(end));
        if path.contains("node_modules") || (is_typescript && !is_declaration) {
            return None;
        }
        let within = path.strip_prefix(&self.cwd).filter(|rest| rest.starts_with('/'))?;
        let whole = format!("{sources}{}", after_units(within, sources.len() - self.cwd.len()));
        let base = [".js", ".mjs", ".cjs", ".ts", ".mts", ".cts"]
            .iter()
            .find_map(|ending| whole.strip_suffix(ending));
        let base = base.map_or(whole.as_str(), |base| base.strip_suffix(".d").unwrap_or(base));
        let candidates = EXTENSIONS.iter().map(|extension| format!("{base}.{extension}"));
        candidates
            .into_iter()
            .find(|file| Path::new(file).exists())
            .filter(|file| file != path)
    }
}

/// `text.slice(units)` of JavaScript, for a text that is no path once it is cut inside a character.
fn after_units(text: &str, units: usize) -> &str {
    let mut passed = 0;
    let start = text.char_indices().find(|(_, character)| {
        let is_after = passed >= units;
        passed += character.len_utf16();
        is_after
    });
    start.map_or("", |(at, _)| &text[at..])
}

fn mapping(key: &str, values: Vec<String>) -> Mapping {
    match key.split_once('*') {
        Some((prefix, _)) => Mapping {
            prefix: prefix.to_string(),
            wildcard: true,
            values,
        },
        None => Mapping {
            prefix: key.to_string(),
            wildcard: false,
            values,
        },
    }
}

/// `sanitizeSpecifier` of `util/modules.ts`: without a leading `!` or `-`, a loader suffix, a query, a fragment and
/// what follows a protocol-like colon.
pub(super) fn sanitized(specifier: &str) -> &str {
    if specifier.starts_with("node:") || specifier.starts_with(['/', ':']) || specifier.starts_with("virtual:") {
        return specifier;
    }
    let subpath = specifier.starts_with('#');
    let start = specifier.len() - specifier.trim_start_matches(['!', '-']).len();
    let rest = &specifier[start..];
    let end = rest
        .char_indices()
        .find(|&(at, character)| matches!(character, '!' | '?') || (character == '#' && at > 0))
        .map_or(rest.len(), |(at, _)| at);
    let name = &rest[..end];
    let colon = name.find(':').filter(|&colon| !subpath && !name[..colon].contains('/'));
    &name[..colon.unwrap_or(name.len())]
}
