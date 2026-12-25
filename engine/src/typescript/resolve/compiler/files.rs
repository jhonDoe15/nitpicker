//! Loading a module from a file or a folder: extensions replaced or added, `moduleSuffixes`, a folder's
//! `package.json` fields and `typesVersions`, then its `index`; and `paths` patterns, which loaders share.
use super::json::Json;
use super::packages::{self, Package};
use super::paths;
use super::{DECLARATION, JAVASCRIPT, JSON, State, TYPESCRIPT};

const REMOVABLE: [&str; 12] = [
    ".d.ts", ".d.mts", ".d.cts", ".mjs", ".mts", ".cjs", ".cts", ".ts", ".js", ".tsx", ".jsx", ".json",
];

pub fn known_extension(path: &str) -> Option<&'static str> {
    REMOVABLE
        .iter()
        .copied()
        .find(|extension| paths::extension_is(path, extension))
}

fn lookup(name: &str, only_failures: bool) -> Option<String> {
    (!only_failures && paths::file_exists(name)).then(|| name.to_string())
}

/// `tryFile`: the name itself, or with each of `moduleSuffixes` before its extension.
pub fn try_file(name: &str, only_failures: bool, state: &State) -> Option<String> {
    let Some(suffixes) = state
        .options
        .module_suffixes
        .as_ref()
        .filter(|suffixes| !suffixes.is_empty())
    else {
        return lookup(name, only_failures);
    };
    let extension = known_extension(name).unwrap_or("");
    let stem = &name[..name.len() - extension.len()];
    suffixes
        .iter()
        .find_map(|suffix| lookup(&format!("{stem}{suffix}{extension}"), only_failures))
}

fn adding(candidate: &str, extensions: u8, original: &str, only_failures: bool, state: &State) -> Option<String> {
    let directory = paths::directory(candidate);
    let only_failures = only_failures || (!directory.is_empty() && !paths::directory_exists(&directory));
    let try_one = |extension: &str| try_file(&format!("{candidate}{extension}"), only_failures, state);
    let wants = |bits: u8| extensions & bits != 0;
    match original {
        ".mjs" | ".mts" | ".d.mts" => wants(TYPESCRIPT)
            .then(|| try_one(".mts"))
            .flatten()
            .or_else(|| wants(DECLARATION).then(|| try_one(".d.mts")).flatten())
            .or_else(|| wants(JAVASCRIPT).then(|| try_one(".mjs")).flatten()),
        ".cjs" | ".cts" | ".d.cts" => wants(TYPESCRIPT)
            .then(|| try_one(".cts"))
            .flatten()
            .or_else(|| wants(DECLARATION).then(|| try_one(".d.cts")).flatten())
            .or_else(|| wants(JAVASCRIPT).then(|| try_one(".cjs")).flatten()),
        ".json" => wants(DECLARATION)
            .then(|| try_one(".d.json.ts"))
            .flatten()
            .or_else(|| wants(JSON).then(|| try_one(".json")).flatten()),
        ".tsx" | ".jsx" => wants(TYPESCRIPT)
            .then(|| try_one(".tsx").or_else(|| try_one(".ts")))
            .flatten()
            .or_else(|| wants(DECLARATION).then(|| try_one(".d.ts")).flatten())
            .or_else(|| {
                wants(JAVASCRIPT)
                    .then(|| try_one(".jsx").or_else(|| try_one(".js")))
                    .flatten()
            }),
        ".ts" | ".d.ts" | ".js" | "" => wants(TYPESCRIPT)
            .then(|| try_one(".ts").or_else(|| try_one(".tsx")))
            .flatten()
            .or_else(|| wants(DECLARATION).then(|| try_one(".d.ts")).flatten())
            .or_else(|| {
                wants(JAVASCRIPT)
                    .then(|| try_one(".js").or_else(|| try_one(".jsx")))
                    .flatten()
            }),
        other => {
            let declaration = [".d.ts", ".d.mts", ".d.cts"]
                .iter()
                .any(|ending| format!("{candidate}{other}").ends_with(ending))
                || is_arbitrary_declaration(&format!("{candidate}{other}"));
            (wants(DECLARATION) && !declaration)
                .then(|| try_one(&format!(".d{other}.ts")))
                .flatten()
        }
    }
}

/// `isDeclarationFileName` for an arbitrary extension: `x.d.css.ts`.
fn is_arbitrary_declaration(name: &str) -> bool {
    paths::extension_is(name, ".ts") && paths::base_name(name).contains(".d.")
}

/// `loadModuleFromFileNoImplicitExtensions`: a name with an extension, which is replaced.
pub fn without_implicit(extensions: u8, candidate: &str, only_failures: bool, state: &State) -> Option<String> {
    let name = paths::base_name(candidate);
    if !name.contains('.') {
        return None;
    }
    let mut stem =
        known_extension(candidate).map_or(candidate, |extension| &candidate[..candidate.len() - extension.len()]);
    if stem == candidate {
        stem = &candidate[..candidate.rfind('.').unwrap_or(candidate.len())];
    }
    adding(stem, extensions, &candidate[stem.len()..], only_failures, state)
}

pub fn from_file(extensions: u8, candidate: &str, only_failures: bool, state: &State) -> Option<String> {
    without_implicit(extensions, candidate, only_failures, state)
        .or_else(|| adding(candidate, extensions, "", only_failures, state))
}

/// `loadFileNameFromPackageJsonField`: a TypeScript file named in full is taken as written once it is there.
pub fn from_package_field(extensions: u8, candidate: &str, only_failures: bool, state: &State) -> Option<String> {
    let implementation = [".ts", ".tsx", ".mts", ".cts"]
        .iter()
        .any(|extension| paths::extension_is(candidate, extension));
    let declaration = [".d.ts", ".d.mts", ".d.cts"]
        .iter()
        .any(|extension| paths::extension_is(candidate, extension));
    if extensions & TYPESCRIPT != 0 && implementation || extensions & DECLARATION != 0 && declaration {
        return try_file(candidate, only_failures, state).map(|_| candidate.to_string());
    }
    without_implicit(extensions, candidate, only_failures, state)
}

/// `nodeLoadModuleByRelativeName`: the candidate as a file unless it ends in a separator, then as a folder.
pub fn by_relative_name(
    extensions: u8,
    candidate: &str,
    only_failures: bool,
    state: &State,
    consider_package: bool,
) -> Option<String> {
    let mut only_failures = only_failures;
    if !paths::has_trailing_separator(candidate) {
        if !only_failures && !paths::directory_exists(&paths::directory(candidate)) {
            only_failures = true;
        }
        if let Some(found) = from_file(extensions, candidate, only_failures, state) {
            return Some(found);
        }
    }
    if !only_failures && !paths::directory_exists(candidate) {
        only_failures = true;
    }
    let package = if only_failures || !consider_package {
        None
    } else {
        packages::info(candidate)
    };
    from_directory(extensions, candidate, only_failures, state, package.as_deref())
}

fn field(content: &Json, name: &str, directory: &str) -> Option<String> {
    let written = content.get(name)?.text().filter(|written| !written.is_empty())?;
    Some(paths::normalize(&paths::combine(directory, written)))
}

fn package_field_loader(extensions: u8, candidate: &str, only_failures: bool, state: &State) -> Option<String> {
    if let Some(found) = from_package_field(extensions, candidate, only_failures, state) {
        return Some(found);
    }
    let expanded = if extensions == DECLARATION {
        TYPESCRIPT | DECLARATION
    } else {
        extensions
    };
    by_relative_name(expanded, candidate, only_failures, state, false)
}

/// `loadNodeModuleFromDirectoryWorker`.
pub fn from_directory(
    extensions: u8,
    candidate: &str,
    only_failures: bool,
    state: &State,
    package: Option<&Package>,
) -> Option<String> {
    let package = package.filter(|package| package.directory == candidate);
    let version_paths = package.and_then(|package| packages::version_paths(&package.content));
    let package_file = package.and_then(|package| {
        let types = (extensions & DECLARATION != 0)
            .then(|| {
                field(&package.content, "typings", &package.directory)
                    .or_else(|| field(&package.content, "types", &package.directory))
            })
            .flatten();
        types.or_else(|| {
            (extensions & (TYPESCRIPT | JAVASCRIPT | DECLARATION) != 0)
                .then(|| field(&package.content, "main", &package.directory))
                .flatten()
        })
    });
    let only_for_file = package_file
        .as_ref()
        .map(|file| !paths::directory_exists(&paths::directory(file)));
    let only_for_index = only_failures || !paths::directory_exists(candidate);
    let index = paths::combine(candidate, "index");
    if let Some(version_paths) = version_paths.filter(|_| {
        package_file
            .as_ref()
            .is_none_or(|file| paths::contains(candidate, file))
    }) {
        let target = package_file.clone().unwrap_or_else(|| index.clone());
        let name = paths::relative(candidate, &target);
        let only = only_for_file.unwrap_or(false) || only_for_index;
        if let Some(found) = with_paths(
            extensions,
            &name,
            candidate,
            &version_paths,
            only,
            state,
            &package_field_loader,
        ) {
            return found;
        }
    }
    if let Some(found) =
        package_file.and_then(|file| package_field_loader(extensions, &file, only_for_file.unwrap_or(false), state))
    {
        return Some(found);
    }
    from_file(extensions, &index, only_for_index, state)
}

/// The `paths` entry that matches: one written without `*` exactly, else the pattern with the longest prefix.
pub fn matched<'p>(paths_option: &'p Json, name: &str) -> Option<(&'p str, Option<String>)> {
    let keys = paths_option.keys();
    if let Some(exact) = keys.iter().find(|key| !key.contains('*') && **key == name) {
        return Some((*exact, None));
    }
    let mut best: Option<(&str, String, usize)> = None;
    for key in keys {
        let Some((prefix, suffix)) = key.split_once('*') else {
            continue;
        };
        if suffix.contains('*') || best.as_ref().is_some_and(|(_, _, length)| prefix.len() <= *length) {
            continue;
        }
        if name.len() >= prefix.len() + suffix.len() && name.starts_with(prefix) && name.ends_with(suffix) {
            best = Some((
                key,
                name[prefix.len()..name.len() - suffix.len()].to_string(),
                prefix.len(),
            ));
        }
    }
    best.map(|(key, star, _)| (key, Some(star)))
}

/// `tryLoadModuleUsingPaths`: `None` when no entry matches, `Some(None)` when one matches and nothing loads.
pub fn with_paths(
    extensions: u8,
    name: &str,
    base: &str,
    paths_option: &Json,
    only_failures: bool,
    state: &State,
    loader: &dyn Fn(u8, &str, bool, &State) -> Option<String>,
) -> Option<Option<String>> {
    let (key, star) = matched(paths_option, name)?;
    let targets: Vec<String> = match paths_option.get(key) {
        Some(Json::List(items)) => items.iter().filter_map(Json::text).map(String::from).collect(),
        Some(Json::Text(text)) => text.chars().map(String::from).collect(),
        _ => Vec::new(),
    };
    Some(targets.into_iter().find_map(|target| {
        let written = star
            .as_ref()
            .filter(|star| !star.is_empty())
            .map_or_else(|| target.to_string(), |star| target.replacen('*', star, 1));
        let candidate = paths::normalize(&paths::combine(base, &written));
        if known_extension(&target).is_some() {
            if let Some(found) = try_file(&candidate, only_failures, state) {
                return Some(found);
            }
        }
        let only = only_failures || !paths::directory_exists(&paths::directory(&candidate));
        loader(extensions, &candidate, only, state)
    }))
}
