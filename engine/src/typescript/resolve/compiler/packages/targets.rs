//! `loadModuleFromExportsOrImports` and `loadModuleFromTargetExportOrImport`: matching a name against an `exports` or
//! `imports` map, conditions, and loading the target, mapped back from the output folders to a source file first.
use super::super::files;
use super::super::json::Json;
use super::super::paths;
use super::super::{DECLARATION, EXPORTS_PATTERN_TRAILERS, JAVASCRIPT, JSON, Search, State, TYPESCRIPT};
use super::{Package, types_condition};
use std::cmp::Ordering;

fn compare_keys(one: &str, other: &str) -> Ordering {
    let star = |key: &str| key.find('*');
    let base = |key: &str| star(key).map_or(key.len(), |at| at + 1);
    match base(other).cmp(&base(one)) {
        Ordering::Equal => {}
        unequal => return unequal,
    }
    match (star(one), star(other)) {
        (None, _) => return Ordering::Greater,
        (_, None) => return Ordering::Less,
        _ => {}
    }
    other.len().cmp(&one.len())
}

fn one_star(key: &str) -> bool {
    key.find('*').is_some_and(|first| Some(first) == key.rfind('*'))
}

pub fn from_map(extensions: u8, name: &str, table: &Json, scope: &Package, imports: bool, state: &State) -> Search {
    if !name.ends_with('/') && !name.contains('*') {
        if let Some(target) = table.get(name) {
            return from_target(extensions, target, "", false, scope, imports, state);
        }
    }
    let mut expanding: Vec<&str> = table
        .keys()
        .into_iter()
        .filter(|key| one_star(key) || key.ends_with('/'))
        .collect();
    expanding.sort_by(|one, other| compare_keys(one, other));
    for key in expanding {
        let target = table.get(key)?;
        let star = key.find('*');
        let trailer = state.features & EXPORTS_PATTERN_TRAILERS != 0
            && !key.ends_with('*')
            && star.is_some_and(|at| name.starts_with(&key[..at]) && name.ends_with(&key[at + 1..]));
        if trailer {
            let at = star.unwrap_or_default();
            let end = name.len().saturating_sub(key.len() - 1 - at);
            let subpath = name.get(at.min(end)..at.max(end)).unwrap_or_default();
            return from_target(extensions, target, subpath, true, scope, imports, state);
        }
        if let Some(prefix) = key.strip_suffix('*').filter(|prefix| name.starts_with(*prefix)) {
            return from_target(extensions, target, &name[prefix.len()..], true, scope, imports, state);
        }
        if name.starts_with(key) {
            return from_target(extensions, target, &name[key.len()..], false, scope, imports, state);
        }
    }
    None
}

fn has_bad_part(parts: &[String]) -> bool {
    parts
        .iter()
        .any(|part| part == ".." || part == "." || part == "node_modules")
}

fn from_text(
    extensions: u8,
    target: &str,
    subpath: &str,
    pattern: bool,
    scope: &Package,
    imports: bool,
    state: &State,
) -> Search {
    if !pattern && !subpath.is_empty() && !target.ends_with('/') {
        return None;
    }
    let expanded = |written: &str| {
        if pattern {
            written.replace('*', subpath)
        } else {
            format!("{written}{subpath}")
        }
    };
    if !target.starts_with("./") {
        let bare = imports && !target.starts_with("../") && !target.starts_with('/') && !paths::is_rooted(target);
        if !bare {
            return None;
        }
        let found = super::super::resolved_from(&expanded(target), &format!("{}/", scope.directory), state);
        return found.map(|(path, _)| Some(path));
    }
    let parts = paths::components(target);
    let parts = if paths::is_relative(target) {
        &parts[1..]
    } else {
        &parts[..]
    };
    if parts.len() > 1 && has_bad_part(&parts[1..]) || has_bad_part(&paths::components(subpath)) {
        return None;
    }
    let final_path = paths::absolute(&expanded(&paths::combine(&scope.directory, target)), "");
    if let Some(found) = input_file(extensions, &final_path, state) {
        return Some(Some(found));
    }
    files::from_package_field(extensions, &final_path, false, state).map(Some)
}

/// `loadModuleFromTargetExportOrImport`.
pub fn from_target(
    extensions: u8,
    target: &Json,
    subpath: &str,
    pattern: bool,
    scope: &Package,
    imports: bool,
    state: &State,
) -> Search {
    match target {
        Json::Text(text) => from_text(extensions, text, subpath, pattern, scope, imports, state),
        Json::Object(_) => target.keys().into_iter().find_map(|condition| {
            let applies = condition == "default"
                || state.conditions.iter().any(|known| known == condition)
                || types_condition(&state.conditions, condition);
            applies
                .then(|| {
                    from_target(
                        extensions,
                        target.get(condition)?,
                        subpath,
                        pattern,
                        scope,
                        imports,
                        state,
                    )
                })
                .flatten()
        }),
        Json::List(items) => items
            .iter()
            .find_map(|item| from_target(extensions, item, subpath, pattern, scope, imports, state)),
        Json::Null => Some(None),
        _ => None,
    }
}

fn extension_ok(extensions: u8, extension: &str) -> bool {
    let wants = |bits: u8| extensions & bits != 0;
    wants(JAVASCRIPT) && matches!(extension, ".js" | ".jsx" | ".mjs" | ".cjs")
        || wants(TYPESCRIPT) && matches!(extension, ".ts" | ".tsx" | ".mts" | ".cts")
        || wants(DECLARATION) && matches!(extension, ".d.ts" | ".d.mts" | ".d.cts")
        || wants(JSON) && extension == ".json"
}

fn input_extensions(path: &str) -> &'static [&'static str] {
    let is = |endings: &[&str]| endings.iter().any(|ending| paths::extension_is(path, ending));
    if is(&[".d.mts", ".mjs", ".mts"]) {
        &[".mts", ".mjs"]
    } else if is(&[".d.cts", ".cjs", ".cts"]) {
        &[".cts", ".cjs"]
    } else if is(&[".d.json.ts"]) {
        &[".json"]
    } else {
        &[".tsx", ".ts", ".jsx", ".js"]
    }
}

/// `tryLoadInputFileForPath`: a target in `outDir` or `declarationDir` read as the source file it was built from.
fn input_file(extensions: u8, final_path: &str, state: &State) -> Option<String> {
    let options = state.options;
    if options.declaration_dir.is_none() && options.out_dir.is_none() || final_path.contains("/node_modules/") {
        return None;
    }
    let common = match (&options.root_dir, &options.config_file_path) {
        (Some(root), _) => paths::absolute(root, ""),
        (None, Some(config)) => paths::absolute(&paths::directory(&paths::slashes(config)), ""),
        (None, None) => return None,
    };
    let mut outputs: Vec<String> = options
        .declaration_dir
        .iter()
        .map(|directory| paths::absolute(&paths::combine(&common, directory), ""))
        .collect();
    if let Some(out) = options
        .out_dir
        .as_ref()
        .filter(|out| Some(*out) != options.declaration_dir.as_ref())
    {
        outputs.push(paths::absolute(&paths::combine(&common, out), ""));
    }
    for output in outputs.iter().filter(|output| paths::contains(output, final_path)) {
        let fragment = final_path.get(output.len() + 1..).unwrap_or_default();
        let base = paths::combine(&common, fragment);
        for extension in [".mjs", ".cjs", ".js", ".json", ".d.mts", ".d.cts", ".d.ts"]
            .into_iter()
            .filter(|extension| paths::extension_is(&base, extension))
        {
            for original in input_extensions(&base)
                .iter()
                .filter(|original| extension_ok(extensions, original))
            {
                let candidate = format!("{}{original}", &base[..base.len() - extension.len()]);
                if paths::file_exists(&candidate) {
                    return files::from_package_field(extensions, &candidate, false, state);
                }
            }
        }
    }
    None
}
