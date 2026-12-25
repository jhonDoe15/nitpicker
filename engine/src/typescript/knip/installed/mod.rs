//! What knip reads from the packages installed for a workspace (`getDependencyMetaData` of `manifest/index.ts`, ISC
//! licensed): the host dependencies a package peers on, the binaries each package installs and the packages that bundle
//! their own types. A manifest that knip would read differently, such as a `bin` or `peerDependencies` of an odd type,
//! hands the workspace back.
#[cfg(test)]
mod tests;

use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// A package that lists a dependency as a peer, with whether that peer is optional.
#[derive(Clone, Debug, PartialEq)]
pub struct Host {
    pub name: String,
    pub peer_optional: bool,
}

/// `hostDependencies`, `installedBinaries` and `hasTypesIncluded` for the packages a workspace lists.
#[derive(Default, Debug, PartialEq)]
pub struct Installed {
    pub hosts: BTreeMap<String, Vec<Host>>,
    pub binaries: BTreeMap<String, BTreeSet<String>>,
    pub typed: BTreeSet<String>,
}

/// `typescript-knip-installed --dir <workspace> [--production]`.
pub fn run(args: &[String]) {
    let mut arguments = crate::cli::Args::new("typescript-knip-installed", args);
    let mut dir = None;
    let mut production = false;
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--dir" => dir = Some(arguments.value("--dir")),
            "--production" => production = true,
            other => arguments.unknown(other),
        }
    }
    let dir = arguments.required(dir, "--dir");
    println!("{}", answer(Path::new(&dir), production));
}

/// The facts of the workspace `dir` (knip's only workspace, so its `cwd` too), as JSON, or the reason it goes back.
pub fn answer(dir: &Path, production: bool) -> Value {
    let manifest = crate::engine::encoding::read_typescript(dir.join("package.json")).ok().and_then(|text| parse(&text));
    let Some(manifest) = manifest else { return json!({ "handBack": ["package.json"] }) };
    let names = match package_names(&manifest, production) {
        Ok(names) => names,
        Err(reason) => return json!({ "handBack": [reason] }),
    };
    match read(dir, &names) {
        Ok(found) => {
            let hosts: Map<String, Value> = found
                .hosts
                .iter()
                .map(|(name, list)| {
                    let list = list.iter().map(|h| json!({ "name": h.name, "isPeerOptional": h.peer_optional }));
                    (name.clone(), Value::Array(list.collect()))
                })
                .collect();
            json!({ "hosts": hosts, "binaries": found.binaries, "typesIncluded": found.typed, "handBack": null })
        }
        Err(reason) => json!({ "handBack": [reason] }),
    }
}

fn parse(text: &str) -> Option<Value> {
    serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()
}

/// The `packageNames` of `addWorkspace`: dependencies, peer dependencies, and development dependencies unless the
/// run is production.
pub(super) fn package_names(manifest: &Value, production: bool) -> Result<Vec<String>, String> {
    let mut names = Vec::new();
    let mut fields = vec!["dependencies", "peerDependencies"];
    if !production {
        fields.push("devDependencies");
    }
    for field in fields {
        match manifest.get(field) {
            None | Some(Value::Null) => {}
            Some(Value::Object(map)) => names.extend(map.keys().cloned()),
            Some(_) => return Err(format!("{field} of the manifest is not an object")),
        }
    }
    Ok(names)
}

/// `loadPackageManifest` for a workspace whose `dir` is its `cwd`: the installed copy in the workspace, else the
/// one at the monorepo root above (`pnpm-workspace.yaml` or `workspaces`).
fn load(dir: &Path, package: &str) -> Option<Value> {
    let read = |base: &Path| {
        let text = crate::engine::encoding::read_typescript(base.join("node_modules").join(package).join("package.json")).ok()?;
        parse(&text)
    };
    read(dir).or_else(|| monorepo_root_above(dir).and_then(|root| read(&root)))
}

fn monorepo_root_above(start: &Path) -> Option<PathBuf> {
    let mut current = start.parent()?;
    loop {
        if current.join("pnpm-workspace.yaml").exists() {
            return Some(current.to_path_buf());
        }
        let manifest = crate::engine::encoding::read_typescript(current.join("package.json")).ok().and_then(|text| parse(&text));
        if let Some(manifest) = manifest
            && truthy(manifest.get("workspaces"))
        {
            return Some(current.to_path_buf());
        }
        current = current.parent()?;
    }
}

fn truthy(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) | Some(Value::Bool(false)) => false,
        Some(Value::String(text)) => !text.is_empty(),
        Some(Value::Number(number)) => number.as_f64().is_some_and(|number| number != 0.0),
        Some(_) => true,
    }
}

pub(super) fn is_definitely_typed(name: &str) -> bool {
    name.starts_with("@types/")
}

/// The loop of `getMetaDataFromPackageJson`.
pub fn read(dir: &Path, package_names: &[String]) -> Result<Installed, String> {
    let mut found = Installed::default();
    for name in package_names {
        let Some(manifest) = load(dir, name) else { continue };
        let default_binary = match name.strip_prefix('@').and_then(|rest| rest.split_once('/')) {
            Some((_, rest)) => rest.to_string(),
            None => name.clone(),
        };
        let binaries: Vec<String> = match manifest.get("bin") {
            Some(Value::String(_)) => vec![default_binary],
            None | Some(Value::Null) => Vec::new(),
            Some(Value::Object(map)) => map.keys().cloned().collect(),
            Some(_) => return Err(format!("bin of {name} is not a string or an object")),
        };
        for binary in binaries {
            found.binaries.entry(binary.clone()).or_default().insert(name.clone());
            found.binaries.entry(name.clone()).or_default().insert(binary);
        }
        let peers = match manifest.get("peerDependencies") {
            None | Some(Value::Null) => Map::new(),
            Some(Value::Object(map)) => map.clone(),
            Some(_) => return Err(format!("peerDependencies of {name} is not an object")),
        };
        for peer in peers.keys() {
            let optional = match manifest.get("peerDependenciesMeta").and_then(|meta| meta.get(peer)) {
                Some(meta) => match meta.get("optional") {
                    None | Some(Value::Null) => false,
                    Some(Value::Bool(flag)) => *flag,
                    Some(_) => return Err(format!("optional peer flag of {peer} in {name}")),
                },
                None => false,
            };
            found.hosts.entry(peer.clone()).or_default().push(Host { name: name.clone(), peer_optional: optional });
        }
        if !is_definitely_typed(name) && (truthy(manifest.get("types")) || truthy(manifest.get("typings"))) {
            found.typed.insert(name.clone());
        }
    }
    Ok(found)
}
