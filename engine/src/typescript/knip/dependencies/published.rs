//! The declaration files of a published package: knip reads the ones its manifest names for the packages they import
//! (`getPublishedTypeDependencies`). This port does not read them, it says whether there may be one to read. In a
//! checkout without build output there is none, so the package needs no knip.
use super::manifest::Manifest;
use serde_json::Value;
use std::path::Path;

/// The fields that `getPublishedTypeManifest` takes from `publishConfig` when it has them.
const FIELDS: [&str; 5] = ["types", "typings", "main", "exports", "typesVersions"];

/// Endings of a named file and of the declaration file next to it (`toDeclarationSpecifier`).
const DECLARATIONS: [(&str, &str); 3] = [(".js", ".d.ts"), (".mjs", ".d.mts"), (".cjs", ".d.cts")];

/// Whether `getPublishedTypeEntryPaths` may find a file. Where knip narrows the targets further (type conditions,
/// targets outside the package) this looks at all of them, so it can say yes to a package without one, never no to
/// a package with one.
pub(super) fn may_have_declarations(manifest: &Manifest, dir: &Path) -> bool {
    if !manifest.is_published() {
        return false;
    }
    let mut targets = vec!["index.d.ts"];
    for field in FIELDS {
        let config = manifest.json.get("publishConfig").and_then(|config| config.get(field));
        if let Some(value) = config.or_else(|| manifest.json.get(field)) {
            strings_of(value, &mut targets);
        }
    }
    targets.iter().any(|target| is_found(dir, target))
}

fn strings_of<'a>(value: &'a Value, found: &mut Vec<&'a str>) {
    match value {
        Value::String(text) => found.push(text),
        Value::Array(items) => items.iter().for_each(|item| strings_of(item, found)),
        Value::Object(entries) => entries.values().for_each(|item| strings_of(item, found)),
        _ => {}
    }
}

/// Whether the target names a declaration file on disk, or is a pattern below a folder that exists.
fn is_found(dir: &Path, target: &str) -> bool {
    if let Some((before, _)) = target.split_once('*') {
        let folder = before.rsplit_once('/').map_or("", |(folder, _)| folder);
        return folder.contains(['{', '[', '(', '?', '!']) || dir.join(folder).is_dir();
    }
    let renamed = DECLARATIONS
        .iter()
        .find_map(|(ending, declaration)| target.strip_suffix(ending).map(|stem| format!("{stem}{declaration}")));
    let file = renamed.unwrap_or_else(|| target.to_string());
    let is_declaration = [".d.ts", ".d.mts", ".d.cts"]
        .iter()
        .any(|ending| file.ends_with(ending));
    is_declaration && dir.join(file).is_file()
}
