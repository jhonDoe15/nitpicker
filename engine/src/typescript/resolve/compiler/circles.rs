//! Whether the configs a `tsconfig.json` names in `extends` name each other in a circle.
use super::extends::{extended_file_by, extended_list, required_configs};
use super::json::{self, Json};
use super::paths;
use rustc_hash::FxHashSet;

fn read(file: &str) -> Json {
    paths::read_text(file).map_or(Json::Undefined, |text| json::read(&text).value)
}

fn comes_back(file: &str, config: &Json, above: &mut Vec<String>, cleared: &mut FxHashSet<String>) -> bool {
    let base = paths::directory(file);
    above.push(file.to_string());
    let parents = extended_list(config);
    let is_circle = parents
        .iter()
        .filter_map(|parent| extended_file_by(required_configs(), parent, &base))
        .any(|parent| {
            above.contains(&parent)
                || (!cleared.contains(&parent) && comes_back(&parent, &read(&parent), above, cleared))
        });
    above.pop();
    cleared.insert(file.to_string());
    is_circle
}

fn referenced(file: &str, config: &Json) -> Vec<String> {
    let base = paths::directory(file);
    let Some(Json::List(references)) = config.get("references") else {
        return Vec::new();
    };
    let named = references
        .iter()
        .filter_map(|reference| reference.get("path").and_then(Json::text));
    named
        .map(|path| paths::absolute(&paths::slashes(path), &base))
        .map(|path| {
            if path.ends_with(".json") {
                path
            } else {
                format!("{path}/tsconfig.json")
            }
        })
        .collect()
}

/// Whether the config or a project it references, however far away, has a circle above it.
pub fn extends_in_a_circle(config: &str) -> bool {
    let mut waiting = vec![paths::slashes(config)];
    let mut seen = FxHashSet::default();
    let mut cleared = FxHashSet::default();
    while let Some(file) = waiting.pop() {
        if !seen.insert(file.clone()) {
            continue;
        }
        let config = read(&file);
        if comes_back(&file, &config, &mut Vec::new(), &mut cleared) {
            return true;
        }
        waiting.extend(referenced(&file, &config));
    }
    false
}

#[cfg(test)]
#[path = "circles_tests.rs"]
mod tests;
