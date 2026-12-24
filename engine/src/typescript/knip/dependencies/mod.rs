//! knip's dependency issues of one workspace, answered without a knip run: unused `dependencies` and
//! `devDependencies`, `unlisted` packages, `unresolved` imports, unlisted `binaries` and referenced
//! `optionalPeerDependencies`. The packages come from the plugin inputs (`handleInput`), the manifest's `imports` and
//! every file the entries reach (`analyzeSourceFile` of `graph/build.ts`), in knip's order, because the first issue of
//! a name in a file is the one it keeps. knip is ISC licensed. Whatever this port cannot answer hands the workspace
//! back.
mod deputy;
mod inputs;
mod issues;
mod manifest;
mod modules;

#[cfg(test)]
mod tests;

use super::files::paths;
use super::unused_exports::module_names;
use super::unused_files::{Hand, export_targets, hand};
use deputy::{Deputy, Reference};
use issues::{Issue, Issues, Kind};
use manifest::Manifest;
use serde_json::{Value, json};
use std::path::Path;

/// `typescript-knip-dependencies --dir <workspace> [--config <knip config JSON file>]`: one JSON object,
/// `{"issues": [{"file", "dependencies", "devDependencies", ...}], "handBack": null}` with knip's issues per
/// workspace-relative file, as its JSON reporter writes them, or `{"handBack": [reasons]}` when knip has to answer.
pub fn run(args: &[String]) {
    let mut arguments = crate::cli::Args::new("typescript-knip-dependencies", args);
    let mut dir = None;
    let mut config = Value::Object(Default::default());
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--dir" => dir = Some(arguments.value("--dir")),
            "--config" => {
                let file = arguments.value("--config");
                config = serde_json::from_str(&crate::cli::args::read(&file)).unwrap_or_else(|problem| {
                    crate::cli::fail(&format!("typescript-knip-dependencies: {file} is not JSON: {problem}"))
                });
            }
            other => arguments.unknown(other),
        }
    }
    let dir = arguments.required(dir, "--dir");
    println!("{}", dependency_issues(Path::new(&dir), &config));
}

/// knip's dependency issues for the workspace `dir` (knip's only workspace) with the knip `config`, or the reasons it
/// cannot say.
pub fn dependency_issues(dir: &Path, config: &Value) -> Value {
    match find(dir, config) {
        Ok(issues) => json!({ "issues": issues, "handBack": null }),
        Err(reasons) => json!({ "handBack": reasons }),
    }
}

fn find(dir: &Path, config: &Value) -> Result<Vec<Value>, Hand> {
    for key in ["include", "exclude", "tags"] {
        if config.get(key).is_some() {
            return hand(format!("config {key}"));
        }
    }
    let manifest = Manifest::read(dir)?;
    let (analysed, files) = module_names(dir, config)?;
    published_types(&manifest, &analysed.globber, &analysed.cwd)?;
    let mut deputy = Deputy::new(dir, &manifest)?;
    let mut issues = Issues::new(&analysed.cwd, config)?;
    for name in manifest_imports(&manifest) {
        deputy.refer(&name);
    }
    inputs::handle_all(&analysed, &manifest, &mut deputy, &mut issues)?;
    let resolver = modules::Resolver::new(&analysed, &manifest)?;
    for (path, found) in &files {
        let file = path.to_string_lossy();
        if let Some(gap) = found.gaps.first() {
            return hand(format!("{gap} in {file}"));
        }
        let imports = resolver.imports(path, &found.named)?;
        for import in &imports.packages {
            let reference =
                Reference { specifier: &import.specifier, type_only: import.type_only, resolved: import.resolved };
            if !deputy.is_listed(&import.package, &reference) {
                issues.add(Issue::at(Kind::Unlisted, &file, &import.package, import.place))?;
            }
        }
        for missing in &imports.unresolved {
            issues.add(Issue::at(Kind::Unresolved, &file, &missing.specifier, missing.place))?;
        }
    }
    let manifest_file = paths::join(&analysed.cwd, "package.json");
    for (kind, name) in deputy.settle() {
        issues.add(Issue {
            kind,
            file: manifest_file.clone(),
            name: name.clone(),
            place: manifest.place(kind, &name),
        })?;
    }
    issues.report(&manifest)
}

/// `getManifestImportDependencies`: the packages that the `#` imports of the manifest map to.
fn manifest_imports(manifest: &Manifest) -> Vec<String> {
    let imports = manifest.json.get("imports").and_then(Value::as_object);
    let targets = imports.into_iter().flatten().filter(|(key, _)| key.starts_with('#'));
    targets
        .flat_map(|(_, value)| export_targets(value))
        .filter_map(|target| super::follow::handle::package_name(&target).map(str::to_string))
        .collect()
}

/// `getPublishedTypeDependencies` reads the declaration files a published package names, which this port does not:
/// a package that is not private goes back to knip when it has any, built ones included.
fn published_types(manifest: &Manifest, globber: &super::files::Globber, cwd: &str) -> Result<(), Hand> {
    if !manifest.is_published() {
        return Ok(());
    }
    match globber.glob(cwd, &["**/*.d.{ts,mts,cts}".to_string()], false) {
        Some(files) if files.is_empty() => Ok(()),
        Some(_) => hand("declaration files of a published package"),
        None => hand("glob"),
    }
}
