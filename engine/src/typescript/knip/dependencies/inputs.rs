//! knip's `handleInput` (`util/create-input-handler.ts`) for the plugin and script inputs of the workspace, as far as
//! it references packages and binaries and reports issues. The files it finds are `unused_files`' part, which hands
//! back the inputs neither side reads: aliases, packages outside `node_modules` and the workspace's own name.
use super::deputy::{Deputy, Reference};
use super::issues::{Issue, Issues, Kind, known};
use super::manifest::Manifest;
use crate::typescript::knip::files::paths;
use crate::typescript::knip::follow::handle::{self, IGNORED_RUNTIME};
use crate::typescript::knip::scripts::text_join;
use crate::typescript::knip::unused_files::{Analysed, Hand, hand};
use serde_json::Value;

pub(super) fn handle_all(
    analysed: &Analysed,
    manifest: &Manifest,
    deputy: &mut Deputy,
    issues: &mut Issues,
) -> Result<(), Hand> {
    let inputs = |key: &str| analysed.plugins[key].as_array().into_iter().flatten();
    for input in inputs("configInputs").chain(inputs("inputs")) {
        match input["type"].as_str().unwrap_or_default() {
            "entry" | "project" | "catalog" => {}
            "ignore" => issues.ignore(input)?,
            _ => handle_input(analysed, manifest, input, deputy, issues)?,
        }
    }
    Ok(())
}

fn handle_input(
    analysed: &Analysed,
    manifest: &Manifest,
    input: &Value,
    deputy: &mut Deputy,
    issues: &mut Issues,
) -> Result<(), Hand> {
    let Some(containing) = input["containingFile"].as_str() else { return Ok(()) };
    let containing = text_join(&analysed.cwd, containing);
    let kind = input["type"].as_str().unwrap_or_default();
    let specifier = input["specifier"].as_str().unwrap_or_default();
    let optional = input["optional"] == true;
    if kind == "binary" {
        if !deputy.has_binary(specifier) && !optional {
            issues.add(Issue::of_input(Kind::Binaries, &containing, specifier))?;
        }
        return Ok(());
    }
    if IGNORED_RUNTIME.contains(&specifier) {
        return Ok(());
    }
    if specifier.contains("node_modules") {
        return hand("input in node_modules");
    }
    let package = handle::package_name(specifier);
    if let Some(package) = package.filter(|_| kind != "deferResolveEntry") {
        let type_only = input["isTypeOnly"] == true;
        let listed = deputy.is_listed(package, &Reference { specifier, type_only, resolved: true });
        if kind == "dependency" && !listed && !optional {
            issues.add(Issue::of_input(Kind::Unlisted, &containing, package))?;
        }
        if kind == "dependency" || listed || manifest.name() == Some(package) {
            return Ok(());
        }
    }
    if optional {
        return Ok(());
    }
    let dir = input.get("dir").and_then(Value::as_str);
    let base_dir = dir.map_or_else(|| paths::dirname(&containing), str::to_string);
    let aliased = specifier.starts_with(['#', '~', '@']);
    let path =
        if aliased || specifier.starts_with('/') { specifier.to_string() } else { text_join(&base_dir, specifier) };
    let base_path = dir.map_or_else(|| containing.clone(), |dir| text_join(dir, "file.ts"));
    if handle::resolve(&path, &base_path).is_some_and(|found| !found.contains("node_modules")) {
        return Ok(());
    }
    if aliased {
        issues.add(Issue::of_input(Kind::Unlisted, &containing, package.unwrap_or(specifier)))
    } else if kind == "deferResolve" && !known(analysed.globber.is_ignored(&path), "gitignore")? {
        issues.add(Issue::of_input(Kind::Unresolved, &containing, specifier))
    } else {
        Ok(())
    }
}
