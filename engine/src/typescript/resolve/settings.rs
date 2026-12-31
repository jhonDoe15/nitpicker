//! What the `tsconfig.json` of a file says apart from how a single module resolves.
use super::CONFIG_NAMES;
use super::compiler::json::Json;
use super::compiler::{config, paths, strictness};
use std::path::Path;

/// The `paths` of a config that takes nothing from another file, as absolute paths in the order JavaScript gives the
/// keys, or `None` when a pattern has no list of paths.
pub fn mapped_paths(config: &Path) -> Option<Vec<(String, Vec<String>)>> {
    let options = config::configured(&paths::slashes(&config.to_string_lossy()));
    let Some(mapping) = options.paths else {
        return Some(Vec::new());
    };
    let base = options.base_url.or(options.paths_base_path)?;
    let absolute = |target: &str| paths::absolute(target, &base);
    let targets = |key: &str| match mapping.get(key) {
        Some(Json::List(items)) => items.iter().map(|item| item.text().map(absolute)).collect(),
        _ => None,
    };
    mapping
        .keys()
        .into_iter()
        .map(|key| Some((key.to_string(), targets(key)?)))
        .collect()
}

/// The configs a build may follow instead of the `tsconfig.json` beside them.
const BUILD_CONFIGS: [&str; 2] = ["tsconfig.app.json", "tsconfig.build.json"];

/// Whether the nearest `tsconfig.json` of a file, up to `root`, turns strict null checks on.
pub fn strict_null_checks(file: &Path, root: &Path) -> Option<bool> {
    let mut beside = Vec::new();
    let mut folders = file.ancestors().skip(1).take_while(|folder| folder.starts_with(root));
    let config = folders.find_map(|folder| {
        beside.extend(
            BUILD_CONFIGS
                .iter()
                .map(|name| folder.join(name))
                .filter(|config| config.exists()),
        );
        Some(folder.join(CONFIG_NAMES[0])).filter(|config| config.exists())
    })?;
    let said = |config: &Path| strictness::null_checks(&paths::slashes(&config.to_string_lossy()));
    let own = said(&config)?;
    beside
        .iter()
        .all(|one| said(one).is_none_or(|other| other == own))
        .then_some(own)
}
