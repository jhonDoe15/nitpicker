//! What kind of dependency a resolved name is: how the project reaches it (an alias, a path, a package) and which
//! list of the manifest names the package. A manifest that makes dependency-cruiser fail, or one the engine reads
//! differently, is an error, and dependency-cruiser reads the file.
use super::Resolution;
use crate::typescript::import_graph::config::patterns::Patterns;
use crate::typescript::imports::gather::walk::extension;
use crate::typescript::knip::picomatch;
use serde_json::{Map, Value};
use std::borrow::Cow;

pub type Kind = Cow<'static, str>;

const NODE_MODULES: &str = "node_modules";
const ALIASED: &str = "aliased";
const TSCONFIG_ALIAS: &str = "aliased-tsconfig";
const TYPES_SCOPE: &str = "@types";

/// The parts of the tsconfig that make a bare name an alias.
#[derive(Default)]
pub struct Aliases {
    pub base_url: Option<String>,
    pub paths: Vec<String>,
}

pub struct Context<'c> {
    pub patterns: &'c Patterns,
    pub aliases: &'c Aliases,
    pub manifest: Option<&'c Value>,
}

pub fn is_relative(name: &str) -> bool {
    name.starts_with("./") || name.starts_with("../") || name == "." || name == ".."
}

fn field<'v>(value: Option<&'v Value>, name: &str) -> Option<&'v Value> {
    value?.get(name)
}

fn without_ending(file: &str) -> &str {
    let bare = &file[..file.len() - extension(file).len()];
    bare.strip_suffix("/index").unwrap_or(bare)
}

/// `path.posix.join(left, right)` for a `right` that is not empty.
fn joined(left: &str, right: &str) -> String {
    let absolute = left.starts_with('/');
    let mut parts: Vec<&str> = Vec::new();
    for part in left.split('/').chain(right.split('/')) {
        match part {
            "" | "." => {}
            ".." if parts.last().is_some_and(|last| *last != "..") => {
                parts.pop();
            }
            ".." if absolute => {}
            _ => parts.push(part),
        }
    }
    let text = parts.join("/");
    let text = if absolute { format!("/{text}") } else { text };
    match (text.is_empty(), right.ends_with('/')) {
        (true, true) => "./".to_string(),
        (true, false) => ".".to_string(),
        (false, true) if text != "/" => format!("{text}/"),
        _ => text,
    }
}

fn is_under_base_url(name: &str, resolved: &str, base_url: Option<&str>) -> bool {
    let Some(base_url) = base_url.filter(|url| !url.is_empty() && name != resolved) else {
        return false;
    };
    without_ending(&joined(base_url, name)).ends_with(without_ending(resolved))
}

/// Whether the name fits one of `keys`, in which a star stands for any text.
fn fits<'k>(patterns: &Patterns, name: &str, keys: impl Iterator<Item = &'k str>) -> Result<bool, String> {
    for key in keys {
        if patterns.test(&format!("^{}$", key.replace('*', ".+")), name)? {
            return Ok(true);
        }
    }
    Ok(false)
}

fn workspaces(manifest: Option<&Value>) -> Result<Vec<&str>, String> {
    let listed = match field(manifest, "workspaces") {
        Some(Value::Object(fields)) => fields.get("packages"),
        listed => listed,
    };
    let Some(items) = listed.and_then(Value::as_array) else {
        return Ok(Vec::new());
    };
    let texts: Option<Vec<&str>> = items.iter().map(Value::as_str).collect();
    texts.ok_or_else(|| "a workspace that is not text".to_string())
}

fn is_workspace(name: &str, resolved: &str, manifest: Option<&Value>) -> Result<bool, String> {
    for workspace in workspaces(manifest)? {
        let glob = if workspace.ends_with('/') {
            format!("{workspace}**")
        } else {
            format!("{workspace}/**")
        };
        for (glob, text) in [(format!("(node_modules/)?{glob}"), name), (glob, resolved)] {
            let matcher = picomatch::Matcher::new(&glob, picomatch::Options::new(false, false));
            let found = matcher.and_then(|matcher| matcher.is_match(text));
            if found.ok_or_else(|| format!("the engine cannot match the workspace {workspace:?}"))? {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

fn alias(name: &str, resolved: &str, context: &Context) -> Result<Vec<&'static str>, String> {
    if is_relative(name) {
        return Ok(Vec::new());
    }
    if is_under_base_url(name, resolved, context.aliases.base_url.as_deref()) {
        return Ok(vec![ALIASED, TSCONFIG_ALIAS, "aliased-tsconfig-base-url"]);
    }
    if fits(context.patterns, name, context.aliases.paths.iter().map(String::as_str))? {
        return Ok(vec![ALIASED, TSCONFIG_ALIAS, "aliased-tsconfig-paths"]);
    }
    let imports = field(context.manifest, "imports").and_then(Value::as_object);
    let keys = imports.iter().flat_map(|imports| imports.keys().map(String::as_str));
    if name.starts_with('#') && fits(context.patterns, name, keys)? {
        return Ok(vec![ALIASED, "aliased-subpath-import"]);
    }
    if is_workspace(name, resolved, context.manifest)? {
        return Ok(vec![ALIASED, "aliased-workspace"]);
    }
    Ok(Vec::new())
}

/// The name of the package that a bare name reaches into.
fn package_of(name: &str) -> &str {
    let parts = if name.starts_with('@') { 2 } else { 1 };
    name.match_indices('/')
        .nth(parts - 1)
        .map_or(name, |(at, _)| &name[..at])
}

/// The kinds of the manifest's dependency lists that hold `entry`, in the manifest's order.
fn declared(manifest: &Map<String, Value>, entry: &str) -> Result<Vec<&'static str>, String> {
    let mut kinds = Vec::new();
    for (list, held) in manifest {
        if !list.contains("ependencies") {
            continue;
        }
        let holds = match held {
            Value::Object(held) => held.contains_key(entry),
            Value::Null => return Err(format!("the field {list} of a package.json is null")),
            _ => false,
        };
        if holds {
            kinds.push(match list.as_str() {
                "dependencies" => "npm",
                "devDependencies" => "npm-dev",
                "optionalDependencies" => "npm-optional",
                "peerDependencies" => "npm-peer",
                _ => "npm-no-pkg",
            });
        }
    }
    Ok(kinds)
}

fn is_bundled(name: &str, manifest: &Map<String, Value>) -> bool {
    ["bundledDependencies", "bundleDependencies"]
        .iter()
        .find_map(|list| manifest.get(*list).and_then(Value::as_array))
        .is_some_and(|bundled| bundled.iter().any(|item| item.as_str() == Some(name)))
}

fn package(name: &str, manifest: Option<&Value>) -> Result<Vec<&'static str>, String> {
    let manifest = match manifest {
        None | Some(Value::Null | Value::Bool(false)) => return Ok(vec!["npm-unknown"]),
        Some(manifest) => manifest.as_object().ok_or("a package.json that is not an object")?,
    };
    let package = package_of(name);
    let mut kinds = declared(manifest, package)?;
    if kinds.is_empty() {
        kinds = declared(manifest, &format!("{TYPES_SCOPE}/{package}"))?;
    }
    if kinds.is_empty() {
        kinds.push("npm-no-pkg");
    }
    if is_bundled(name, manifest) {
        kinds.push("npm-bundled");
    }
    Ok(kinds)
}

/// The kinds of a dependency on `name`, before those of the statement that names it.
pub fn located(found: &Resolution, name: &str, context: &Context) -> Result<Vec<&'static str>, String> {
    if found.could_not_resolve {
        return Ok(vec!["unknown"]);
    }
    let mut kinds = alias(name, &found.resolved, context)?;
    let external = found.resolved.contains(NODE_MODULES);
    if found.core_module {
        kinds.push("core");
    } else if is_relative(name) || (!kinds.is_empty() && !external) {
        kinds.push("local");
    } else if external {
        kinds.extend(package(name, context.manifest)?);
    } else {
        kinds.push("undetermined");
    }
    Ok(kinds)
}
