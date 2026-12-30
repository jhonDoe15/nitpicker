//! Declaration files in knip's analysis: those the workspace's `tsconfig.json` takes in are entries
//! (`definitionPaths` in `build`, from `loadTSConfig` and `expandFileNames`), and one without exports is ambient, so
//! it is never an unused file. `Resolver` has refused a config with `extends`, `references` or output folders by now.
use super::super::configs::strip_json_comments;
use super::super::files::{paths, sync_glob};
use super::{Hand, is_declaration};
use crate::engine::encoding::read_typescript;
use oxc_allocator::Allocator;
use oxc_parser::Parser;
use oxc_span::SourceType;
use serde_json::Value;
use std::path::Path;

/// The declaration files that `files` and `include` of the config name, as patterns relative to the workspace.
pub(super) fn entries(cwd: &str) -> Result<Vec<String>, Hand> {
    let config = Path::new(cwd).join("tsconfig.json");
    if !config.is_file() {
        return Ok(Vec::new());
    }
    let text = read_typescript(&config).unwrap_or_default();
    let config: Value =
        serde_json::from_str(&strip_json_comments(text.trim_start_matches('\u{feff}'))).unwrap_or_default();
    let (Some(files), Some(include), Some(exclude)) = (
        patterns(&config["files"], cwd, false),
        patterns(&config["include"], cwd, true),
        patterns(&config["exclude"], cwd, true),
    ) else {
        return Ok(Vec::new());
    };
    let mut wanted = match (include, &files) {
        (Some(include), _) => include,
        (None, Some(_)) => Vec::new(),
        (None, None) => vec![paths::join(cwd, "**/*")],
    };
    let mut named = files.unwrap_or_default();
    if !wanted.is_empty() {
        let left_out = exclude
            .unwrap_or_default()
            .into_iter()
            .chain([paths::join(cwd, "node_modules/**")]);
        wanted.extend(left_out.map(|pattern| format!("!{pattern}")));
        named.extend(sync_glob(cwd, &wanted).ok_or_else(|| vec!["glob of the tsconfig".to_string()])?);
    }
    named.retain(|file| is_declaration(file));
    let real = |file: String| std::fs::canonicalize(&file).map_or(file, |real| real.to_string_lossy().into_owned());
    Ok(named
        .into_iter()
        .map(|file| paths::relative(cwd, &real(file)))
        .collect())
}

/// `resolvePatterns`: an outer `None` for a value that makes knip drop the config.
fn patterns(value: &Value, cwd: &str, expands: bool) -> Option<Option<Vec<String>>> {
    if matches!(value, Value::Null) {
        return Some(None);
    }
    let resolved = value.as_array()?.iter().map(|pattern| {
        let pattern = pattern.as_str()?;
        let path = if pattern.starts_with('/') {
            pattern.to_string()
        } else {
            paths::join(cwd, pattern)
        };
        let base = pattern.rsplit('/').next().unwrap_or_default();
        let is_folder = !pattern.contains(['*', '?']) && (matches!(base, "." | "..") || !base.contains('.'));
        Some(if expands && is_folder {
            paths::join(&path, "**/*")
        } else {
            path
        })
    });
    resolved.collect::<Option<Vec<String>>>().map(Some)
}

/// `isAmbientDeclarationFile`: a declaration file whose module record lists no export.
pub(super) fn is_ambient(file: &str) -> bool {
    let Ok(text) = read_typescript(file) else {
        return false;
    };
    let allocator = Allocator::default();
    let source_type = SourceType::from_path(file).unwrap_or_default().with_unambiguous(true);
    let record = Parser::new(&allocator, &text, source_type).parse().module_record;
    record.local_export_entries.is_empty()
        && record.indirect_export_entries.is_empty()
        && record.star_export_entries.is_empty()
}
