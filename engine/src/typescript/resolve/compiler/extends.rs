//! The configs that a `tsconfig.json` names in `extends`.
use super::json::Json;
use super::paths;
use oxc_resolver::{ResolveOptions, Resolver};
use std::path::Path;
use std::sync::OnceLock;

/// How the compiler finds a config named like a package in `extends`: its `exports`, else the `tsconfig` field of
/// its `package.json`, else its `tsconfig.json`.
fn package_configs() -> &'static Resolver {
    static PACKAGES: OnceLock<Resolver> = OnceLock::new();
    PACKAGES.get_or_init(|| resolver_under(&["node", "import"]))
}

/// The same under the conditions of a `require`, which the linked compiler reads `exports` with.
pub(super) fn required_configs() -> &'static Resolver {
    static PACKAGES: OnceLock<Resolver> = OnceLock::new();
    PACKAGES.get_or_init(|| resolver_under(&["node", "require", "types"]))
}

fn resolver_under(conditions: &[&str]) -> Resolver {
    Resolver::new(ResolveOptions {
        condition_names: conditions.iter().map(ToString::to_string).collect(),
        extensions: vec![".json".into()],
        main_fields: vec!["tsconfig".into()],
        main_files: vec!["tsconfig".into()],
        ..ResolveOptions::default()
    })
}

/// The file an `extends` entry names, as `getExtendsConfigPath` finds it.
pub(super) fn extended_file(written: &str, base: &str) -> Option<String> {
    extended_file_by(package_configs(), written, base)
}

pub(super) fn extended_file_by(packages: &Resolver, written: &str, base: &str) -> Option<String> {
    let written = paths::slashes(written);
    if paths::is_rooted(&written) || written.starts_with("./") || written.starts_with("../") {
        let found = paths::absolute(&written, base);
        if paths::file_exists(&found) || found.ends_with(".json") {
            return Some(found);
        }
        let with_json = format!("{found}.json");
        return paths::file_exists(&with_json).then_some(with_json);
    }
    if written.is_empty() {
        return None;
    }
    let found = packages.resolve(Path::new(base), &written).ok()?;
    Some(paths::slashes(&found.into_path_buf().to_string_lossy()))
}

pub(super) fn extended_list(config: &Json) -> Vec<String> {
    match config.get("extends") {
        Some(Json::Text(one)) => vec![one.clone()],
        Some(Json::List(many)) => many.iter().filter_map(Json::text).map(String::from).collect(),
        _ => Vec::new(),
    }
}
