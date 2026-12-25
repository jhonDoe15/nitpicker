//! `package.json` as module resolution reads it: the file of a folder, the package scope of a folder, its
//! `typesVersions`, and its `imports` and `exports` maps for `#` names and for the package's own name.
mod node_modules;
mod targets;
mod versions;

pub use node_modules::from_node_modules;

use super::json::{self, Json};
use super::paths;
use super::{DECLARATION, IMPORTS_PATTERN_ROOT, Search, State, TYPESCRIPT};
use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex};

pub struct Package {
    pub directory: String,
    pub content: Json,
}

static INFOS: LazyLock<Mutex<HashMap<String, Option<Arc<Package>>>>> = LazyLock::new(Default::default);

/// `getPackageJsonInfo`: the `package.json` of the folder, when the folder has one.
pub fn info(directory: &str) -> Option<Arc<Package>> {
    if let Some(known) = INFOS.lock().expect("lock").get(directory) {
        return known.clone();
    }
    let file = paths::combine(directory, "package.json");
    let found = (paths::directory_exists(directory) && paths::file_exists(&file)).then(|| {
        let text = paths::read_text(&file).unwrap_or_default();
        Arc::new(Package {
            directory: directory.to_string(),
            content: json::package(&text),
        })
    });
    INFOS.lock().expect("lock").insert(directory.to_string(), found.clone());
    found
}

/// `getPackageScopeForPath`: the nearest folder at or above `directory` with a `package.json`.
pub fn scope(directory: &str) -> Option<Arc<Package>> {
    let mut directory = paths::absolute(directory, "");
    loop {
        if let Some(found) = info(&directory) {
            return Some(found);
        }
        let parent = paths::directory(&directory);
        if parent == directory {
            return None;
        }
        directory = parent;
    }
}

/// The `typesVersions` paths of the first key whose range the compiler version satisfies.
pub fn version_paths(content: &Json) -> Option<Json> {
    let versions = content
        .get("typesVersions")
        .filter(|versions| versions.is_object_like())?;
    let key = versions.keys().into_iter().find(|key| versions::matches(key))?;
    versions.get(key).filter(|found| found.is_object_like()).cloned()
}

pub fn types_condition(conditions: &[String], key: &str) -> bool {
    conditions.iter().any(|condition| condition == "types") && key.strip_prefix("types@").is_some_and(versions::matches)
}

/// `loadModuleFromImports` for a name that starts with `#`.
pub fn from_imports(extensions: u8, name: &str, directory: &str, state: &State) -> Search {
    if name == "#" || name.starts_with("#/") && state.features & IMPORTS_PATTERN_ROOT == 0 {
        return None;
    }
    let scope = scope(directory)?;
    let imports = scope.content.get("imports").filter(|imports| imports.is_truthy())?;
    targets::from_map(extensions, name, imports, &scope, true, state)
}

fn after_name(name: &str, package_name: &str) -> Option<String> {
    let parts = paths::components(name);
    let own = paths::components(package_name);
    if own
        .iter()
        .enumerate()
        .any(|(index, part)| parts.get(index) != Some(part))
    {
        return None;
    }
    let trailing = &parts[own.len()..];
    Some(if trailing.is_empty() {
        ".".to_string()
    } else {
        format!("./{}", trailing.join("/"))
    })
}

/// `loadModuleFromSelfNameReference`: the package's own name through its `exports`.
pub fn from_self_name(extensions: u8, name: &str, directory: &str, state: &State) -> Search {
    let scope = scope(directory)?;
    scope.content.get("exports").filter(|exports| exports.is_truthy())?;
    let package_name = scope.content.get("name")?.text()?.to_string();
    let subpath = after_name(name, &package_name)?;
    if !directory.contains("/node_modules/") {
        return from_exports(&scope, extensions, &subpath, state);
    }
    let priority = extensions & (TYPESCRIPT | DECLARATION);
    from_exports(&scope, priority, &subpath, state)
        .or_else(|| from_exports(&scope, extensions & !priority, &subpath, state))
}

fn no_dot_key(value: &Json) -> bool {
    !value.keys().iter().any(|key| key.starts_with('.'))
}

/// `loadModuleFromExports`.
pub fn from_exports(scope: &Package, extensions: u8, subpath: &str, state: &State) -> Search {
    let exports = scope.content.get("exports")?;
    if subpath == "." {
        let main = match exports {
            Json::Text(_) | Json::List(_) => Some(exports),
            Json::Object(_) if no_dot_key(exports) => Some(exports),
            Json::Object(_) => exports.get("."),
            _ => None,
        };
        return main
            .filter(|main| main.is_truthy())
            .and_then(|main| targets::from_target(extensions, main, "", false, scope, false, state));
    }
    let all_dotted = matches!(exports, Json::Object(_)) && exports.keys().iter().all(|key| key.starts_with('.'));
    if all_dotted {
        return targets::from_map(extensions, subpath, exports, scope, false, state);
    }
    None
}
