//! Module resolution as TypeScript 6.0.3 does it with `moduleResolution: bundler`, `allowJs` and
//! `resolveJsonModule`: `paths`, `baseUrl` and `rootDirs`, files and folders, `package.json` `imports` and the
//! package's own name. Looking a package up in `node_modules` is left to the caller, since its answer is always an
//! external library. Ported from the compiler's `moduleNameResolver.ts`, so that every engine rule that follows an
//! import reads the file the TypeScript rule reads.
pub mod config;
mod extends;
mod files;
pub mod json;
mod packages;
pub mod paths;
pub mod strictness;

use config::Options;

pub const TYPESCRIPT: u8 = 1;
pub const JAVASCRIPT: u8 = 2;
pub const DECLARATION: u8 = 4;
pub const JSON: u8 = 8;

const IMPORTS: u8 = 2;
const SELF_NAME: u8 = 4;
const EXPORTS: u8 = 8;
const EXPORTS_PATTERN_TRAILERS: u8 = 16;
const IMPORTS_PATTERN_ROOT: u8 = 64;
const BUNDLER_FEATURES: u8 = 94;

/// A lookup that answered: `Some(Some)` found, `Some(None)` mapped to nothing; `None` goes on to the next lookup.
type Search = Option<Option<String>>;

pub struct State<'s> {
    options: &'s Options,
    features: u8,
    conditions: Vec<String>,
    extensions: u8,
}

/// What the compiler resolves `name` to from `containing`: the file and whether it is an external library import.
pub fn resolve(name: &str, containing: &str, options: &Options) -> Option<(String, bool)> {
    let mut features = BUNDLER_FEATURES;
    match options.package_exports {
        Some(true) => features |= EXPORTS,
        Some(false) => features &= !EXPORTS,
        None => {}
    }
    match options.package_imports {
        Some(true) => features |= IMPORTS,
        Some(false) => features &= !IMPORTS,
        None => {}
    }
    let conditions = ["import", "types"]
        .into_iter()
        .map(String::from)
        .chain(options.custom_conditions.iter().cloned())
        .collect();
    let extensions = TYPESCRIPT | JAVASCRIPT | DECLARATION | JSON;
    let state = State {
        options,
        features,
        conditions,
        extensions,
    };
    resolved_from(name, &paths::directory(&paths::slashes(containing)), &state)
}

/// `getOriginalAndResolvedFileName`: an external library reached by a bare name is read at its real path.
fn real(found: String, external: bool, name: &str, state: &State) -> String {
    if !external || is_relative_or_rooted(name) || state.options.preserve_symlinks {
        return found;
    }
    std::fs::canonicalize(&found).map_or(found, |real| paths::normalize(&paths::slashes(&real.to_string_lossy())))
}

fn is_relative_or_rooted(name: &str) -> bool {
    paths::is_relative(name) || paths::is_rooted(name)
}

fn loader(extensions: u8, candidate: &str, only_failures: bool, state: &State) -> Option<String> {
    files::by_relative_name(extensions, candidate, only_failures, state, true)
}

fn with_root_dirs(name: &str, directory: &str, state: &State) -> Option<String> {
    let roots = state.options.root_dirs.as_ref()?;
    let candidate = paths::normalize(&paths::combine(directory, name));
    let mut matched: Option<(&String, String)> = None;
    for root in roots {
        let normalized = paths::with_trailing_separator(&paths::normalize(root));
        let longer = matched
            .as_ref()
            .is_none_or(|(_, prefix)| prefix.len() < normalized.len());
        if candidate.starts_with(&normalized) && longer {
            matched = Some((root, normalized));
        }
    }
    let (matched_root, prefix) = matched?;
    if let Some(found) = loader(state.extensions, &candidate, !paths::directory_exists(directory), state) {
        return Some(found);
    }
    let suffix = &candidate[prefix.len()..];
    roots.iter().filter(|root| *root != matched_root).find_map(|root| {
        let other = paths::combine(&paths::normalize(root), suffix);
        loader(
            state.extensions,
            &other,
            !paths::directory_exists(&paths::directory(&other)),
            state,
        )
    })
}

/// `tryLoadModuleUsingOptionalResolutionSettings`: `paths` for a name that is not relative, then `baseUrl` for a
/// bare name or `rootDirs` for a relative one; a `paths` entry that matches ends the search here.
fn with_settings(name: &str, directory: &str, state: &State) -> Option<String> {
    let options = state.options;
    if let Some(mapping) = options.paths.as_ref().filter(|_| !paths::is_relative(name)) {
        let current = || {
            std::env::current_dir()
                .map(|found| paths::slashes(&found.to_string_lossy()))
                .unwrap_or_default()
        };
        let base = options
            .base_url
            .clone()
            .or_else(|| options.paths_base_path.clone())
            .unwrap_or_else(current);
        if let Some(found) = files::with_paths(state.extensions, name, &base, mapping, false, state, &loader) {
            return found;
        }
    }
    if is_relative_or_rooted(name) {
        return with_root_dirs(name, directory, state);
    }
    let base = options.base_url.as_ref()?;
    let candidate = paths::normalize(&paths::combine(base, name));
    loader(
        state.extensions,
        &candidate,
        !paths::directory_exists(&paths::directory(&candidate)),
        state,
    )
}

/// `nodeModuleNameResolverWorker` from a folder, with the real path of an external library.
fn resolved_from(name: &str, directory: &str, state: &State) -> Option<(String, bool)> {
    let (found, external) = tried(name, directory, state)?;
    Some((real(found, external, name, state), external))
}

/// `tryResolve` of `nodeModuleNameResolverWorker`.
fn tried(name: &str, directory: &str, state: &State) -> Option<(String, bool)> {
    if let Some(found) = with_settings(name, directory, state) {
        let external = found.contains("/node_modules/");
        return Some((found, external));
    }
    if is_relative_or_rooted(name) {
        let combined = paths::combine(directory, name);
        let parts = paths::components(&combined);
        let last_is_dots = parts.last().is_some_and(|last| last == "." || last == "..");
        let normalized = paths::normalize(&combined);
        let candidate = if last_is_dots {
            paths::with_trailing_separator(&normalized)
        } else {
            normalized
        };
        let found = loader(state.extensions, &candidate, false, state)?;
        return Some((found, parts.iter().any(|part| part == "node_modules")));
    }
    if state.features & IMPORTS != 0 && name.starts_with('#') {
        if let Some(found) = packages::from_imports(state.extensions, name, directory, state) {
            return found.map(|found| (found, false));
        }
    }
    if state.features & SELF_NAME != 0 {
        if let Some(found) = packages::from_self_name(state.extensions, name, directory, state) {
            return found.map(|found| (found, false));
        }
    }
    if name.contains(':') {
        return None;
    }
    packages::from_node_modules(state.extensions, name, directory, state).map(|found| (found, true))
}
