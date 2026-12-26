use serde::Deserialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

#[derive(Clone, Debug, Default, Deserialize)]
pub struct Module {
    pub name: String,
    pub dir: String,
    #[serde(default)]
    pub dependencies: BTreeSet<String>,
    #[serde(default, rename = "devDependencies")]
    pub dev_dependencies: BTreeSet<String>,
    #[serde(default)]
    pub entries: Vec<String>,
    #[serde(default)]
    pub aliases: Vec<String>,
}

#[derive(Debug, Default, Deserialize)]
pub struct Modules(pub Vec<Module>);

fn folder(file: &str) -> &str {
    file.rsplit_once('/').map_or("", |(folder, _)| folder)
}

fn json(path: &Path) -> Option<Value> {
    serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()
}

fn keys(manifest: &Value, field: &str) -> BTreeSet<String> {
    manifest[field]
        .as_object()
        .into_iter()
        .flatten()
        .map(|(name, _)| name.clone())
        .collect()
}

fn inside(dir: &str, path: &str) -> String {
    let path = path.trim_start_matches("./");
    if dir.is_empty() {
        path.to_string()
    } else {
        format!("{dir}/{path}")
    }
}

const BUILTINS: &[&str] = &[
    "assert",
    "async_hooks",
    "buffer",
    "child_process",
    "cluster",
    "console",
    "constants",
    "crypto",
    "dgram",
    "diagnostics_channel",
    "dns",
    "domain",
    "events",
    "fs",
    "http",
    "http2",
    "https",
    "inspector",
    "module",
    "net",
    "os",
    "path",
    "perf_hooks",
    "process",
    "punycode",
    "querystring",
    "readline",
    "repl",
    "stream",
    "string_decoder",
    "sys",
    "timers",
    "tls",
    "trace_events",
    "tty",
    "url",
    "util",
    "v8",
    "vm",
    "wasi",
    "worker_threads",
    "zlib",
];

fn package_name(specifier: &str) -> &str {
    let scoped = usize::from(specifier.starts_with('@'));
    specifier
        .match_indices('/')
        .nth(scoped)
        .map_or(specifier, |(at, _)| &specifier[..at])
}

fn entries(dir: &str, manifest: &Value) -> Vec<String> {
    let exports = &manifest["exports"];
    let written = exports.as_str().or_else(|| exports["."].as_str());
    let written = written.or_else(|| manifest["main"].as_str().filter(|_| exports.is_null()));
    written.map(|path| inside(dir, path)).into_iter().collect()
}

fn package(project: &Path, dir: &str) -> Option<Module> {
    let manifest = json(&project.join(inside(dir, "package.json")))?;
    let mut dependencies = keys(&manifest, "dependencies");
    dependencies.extend(keys(&manifest, "peerDependencies"));
    dependencies.extend(keys(&manifest, "optionalDependencies"));
    let config = std::fs::read_to_string(project.join(inside(dir, "tsconfig.json"))).unwrap_or_default();
    let mapped = config.contains("\"paths\"") || config.contains("\"baseUrl\"") || config.contains("\"extends\"");
    let mut aliases: Vec<String> = keys(&manifest, "imports").into_iter().collect();
    aliases.extend(mapped.then(|| "*".to_string()));
    Some(Module {
        name: manifest["name"].as_str().unwrap_or(dir).to_string(),
        dir: dir.to_string(),
        dependencies,
        dev_dependencies: keys(&manifest, "devDependencies"),
        entries: entries(dir, &manifest),
        aliases,
    })
}

fn cargo(project: &Path, dir: &str) -> Option<Module> {
    let text = std::fs::read_to_string(project.join(inside(dir, "Cargo.toml"))).ok()?;
    let manifest: toml::Table = text.parse().ok()?;
    let name = manifest.get("package")?.get("name")?.as_str()?.to_string();
    let listed = |field: &str| -> BTreeSet<String> {
        manifest
            .get(field)
            .and_then(toml::Value::as_table)
            .into_iter()
            .flatten()
            .map(|(key, _)| key.clone())
            .collect()
    };
    Some(Module {
        name,
        dir: dir.to_string(),
        dependencies: listed("dependencies"),
        dev_dependencies: listed("dev-dependencies"),
        ..Module::default()
    })
}

fn java(file: &str) -> Option<String> {
    let at = file.find("src/")?;
    Some(file[..at].trim_end_matches('/').to_string())
}

impl Modules {
    pub fn found(project: &Path, files: &[String]) -> Modules {
        let mut found: BTreeMap<String, Module> = BTreeMap::new();
        for file in files {
            if file.ends_with(".java") {
                let dir = java(file).unwrap_or_default();
                found.entry(dir.clone()).or_insert_with(|| Module {
                    name: dir.clone(),
                    dir,
                    ..Module::default()
                });
                continue;
            }
            let rust = file.ends_with(".rs");
            let mut dir = folder(file);
            loop {
                let read = if rust {
                    cargo(project, dir)
                } else {
                    package(project, dir)
                };
                if let Some(module) = read {
                    found.entry(module.dir.clone()).or_insert(module);
                    break;
                }
                if dir.is_empty() {
                    break;
                }
                dir = folder(dir);
            }
        }
        Modules(found.into_values().collect())
    }

    pub fn owner(&self, file: &str) -> Option<&Module> {
        self.holders(file).max_by_key(|module| module.dir.len())
    }

    fn holders<'m, 'f>(&'m self, file: &'f str) -> impl Iterator<Item = &'m Module> + use<'m, 'f> {
        self.0.iter().filter(move |module| {
            module.dir.is_empty() || file.strip_prefix(&module.dir).is_some_and(|rest| rest.starts_with('/'))
        })
    }

    pub fn external(&self, file: &str, specifier: &str) -> bool {
        if specifier.starts_with("node:") || BUILTINS.contains(&package_name(specifier)) {
            return true;
        }
        let name = package_name(specifier);
        let own = self.owner(file).is_some_and(|module| module.name == name);
        let declared = |module: &Module| module.dependencies.contains(name) || module.dev_dependencies.contains(name);
        !own && !self.aliased(file, specifier) && self.holders(file).any(declared)
    }

    pub fn aliased(&self, file: &str, specifier: &str) -> bool {
        let Some(module) = self.owner(file) else { return false };
        module.aliases.iter().any(|alias| {
            if alias == "*" {
                return specifier.starts_with('@') && specifier.starts_with("@/") || specifier.starts_with('~');
            }
            specifier.starts_with(alias.trim_end_matches('*'))
        })
    }

    pub fn depends(&self, from: &Module, on: &str) -> bool {
        self.follows(from, on, false)
    }

    pub fn loops(&self, from: &Module, on: &str) -> bool {
        self.follows(from, on, true)
    }

    fn follows(&self, from: &Module, on: &str, development: bool) -> bool {
        let listed = |module: &Module| -> Vec<String> {
            let extra = module.dev_dependencies.iter().filter(|_| development);
            module.dependencies.iter().chain(extra).cloned().collect()
        };
        let mut pending = listed(from);
        let mut seen = BTreeSet::new();
        while let Some(name) = pending.pop() {
            if name == on {
                return true;
            }
            let next = self.0.iter().find(|module| module.name == name);
            if seen.insert(name) {
                pending.extend(next.into_iter().flat_map(listed));
            }
        }
        false
    }
}
