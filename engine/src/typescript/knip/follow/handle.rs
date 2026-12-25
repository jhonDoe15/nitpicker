//! knip's `handleInput` for a `config` input: the config file it names, as an absolute path, when knip goes on to
//! read it. A package name that the workspace lists, or that names no local file, ends there; whatever needs the
//! dependency bookkeeping or a resolution this port cannot repeat is `Pending`.
use super::ignored::may_be_ignored;
use crate::typescript::knip::configs::truthy;
use crate::typescript::knip::scripts::text_join;
use oxc_resolver::{ResolveOptions, Resolver, TsconfigDiscovery};
use serde_json::Value;
use std::path::Path;
use std::sync::OnceLock;

pub enum Handled {
    File(String),
    Nothing,
    Pending(&'static str),
}

pub const IGNORED_RUNTIME: [&str; 3] = ["node", "bun", "deno"];

/// `input` is a config input whose `containingFile` is relative to `cwd` (the workspace, absolute).
pub fn handle(input: &Value, cwd: &str, manifest: &Value) -> Handled {
    let Some(specifier) = input["specifier"].as_str() else {
        return Handled::Pending("config input without a name");
    };
    let containing = text_join(cwd, input["containingFile"].as_str().unwrap_or("package.json"));
    let dir = match input.get("dir") {
        None => None,
        Some(Value::String(dir)) if dir.starts_with('/') => Some(dir.as_str()),
        Some(_) => return Handled::Pending("config input with a relative dir"),
    };
    if IGNORED_RUNTIME.contains(&specifier) {
        return Handled::Nothing;
    }
    if specifier.contains("node_modules") || specifier.contains(['?', '#']) {
        return Handled::Pending("config input in node_modules, with a query or an import alias");
    }
    let joinable = !specifier.starts_with(['#', '~', '@', '/']);
    let (file_path, base_path) = placed(specifier, &containing, dir);
    if let Some(name) = package_name(specifier) {
        if manifest.get("name").and_then(Value::as_str) == Some(name) {
            return Handled::Pending("config input names the workspace itself");
        }
        if is_listed(manifest, name) || specifier.starts_with("node:") {
            return Handled::Nothing;
        }
        if BUILTINS.contains(&name) || OBJECT_KEYS.contains(&name) {
            return Handled::Pending("config name that may be a builtin or an inherited key");
        }
        if !joinable {
            return Handled::Pending("config package that is not listed");
        }
        return match resolve(&file_path, &base_path) {
            None => Handled::Nothing,
            Some(_) if may_have_host(cwd, manifest, name) => Handled::Pending("config package that a peer may cover"),
            Some(found) => found_file(found, cwd),
        };
    }
    if !joinable && !specifier.starts_with('/') {
        return Handled::Pending("config input through an alias");
    }
    match resolve(&file_path, &base_path) {
        Some(found) => found_file(found, cwd),
        None => Handled::Nothing,
    }
}

/// Where `handleInput` looks for `specifier`: its path, joined to the input's `dir` or to the folder of the file that
/// names it unless it is absolute or an alias, and the file the path is resolved from.
pub fn placed(specifier: &str, containing: &str, dir: Option<&str>) -> (String, String) {
    let base_dir = dir.map_or_else(|| dirname(containing), str::to_string);
    let is_whole = specifier.starts_with(['#', '~', '@', '/']);
    let file_path = if is_whole {
        specifier.to_string()
    } else {
        text_join(&base_dir, specifier)
    };
    (
        file_path,
        dir.map_or_else(|| containing.to_string(), |dir| text_join(dir, "file.ts")),
    )
}

/// What knip does with a resolved path: a file inside the workspace that is not gitignored is the config file.
fn found_file(found: String, cwd: &str) -> Handled {
    match found {
        found if !found.contains("node_modules") => {
            let relative = found.strip_prefix(cwd).and_then(|rest| rest.strip_prefix('/'));
            match relative {
                Some(relative) if may_be_ignored(Path::new(cwd), relative) => {
                    Handled::Pending("config file may be gitignored")
                }
                Some(_) => Handled::File(found),
                None => Handled::Nothing,
            }
        }
        _ => Handled::Nothing,
    }
}

/// Whether an installed package the workspace lists names `name` as a peer dependency, which makes knip count the
/// name as used (`getHostDependenciesFor`); every `node_modules` up the tree is read, more than knip reads.
fn may_have_host(cwd: &str, manifest: &Value, name: &str) -> bool {
    let fields = ["dependencies", "devDependencies", "peerDependencies"];
    let listed = fields
        .iter()
        .filter_map(|field| manifest.get(field).and_then(Value::as_object))
        .flat_map(|names| names.keys());
    let listed: Vec<&String> = listed.collect();
    Path::new(cwd).ancestors().any(|dir| {
        listed.iter().any(|package| {
            let file = dir.join("node_modules").join(package.as_str()).join("package.json");
            let Ok(text) = crate::engine::encoding::read_typescript(&file) else {
                return file.exists();
            };
            match serde_json::from_str::<Value>(&text) {
                Ok(installed) => installed
                    .get("peerDependencies")
                    .and_then(Value::as_object)
                    .is_some_and(|peers| peers.contains_key(name)),
                Err(_) => true,
            }
        })
    })
}

pub fn dirname(path: &str) -> String {
    match path.rfind('/') {
        Some(0) => "/".to_string(),
        Some(slash) => path[..slash].to_string(),
        None => ".".to_string(),
    }
}

/// `getPackageNameFromModuleSpecifier` of knip.
pub fn package_name(specifier: &str) -> Option<&str> {
    let bytes = specifier.as_bytes();
    let name_start = |byte: u8| byte.is_ascii_alphanumeric();
    let starts_like = match bytes.first() {
        Some(b'@') => bytes
            .get(1)
            .is_some_and(|&byte| name_start(byte) || matches!(byte, b'.' | b'_' | b'~')),
        Some(&byte) => name_start(byte),
        None => false,
    };
    if !starts_like {
        return None;
    }
    let mut start = 0;
    if bytes[0] == b'@' {
        match specifier[1..].find('/') {
            None => return Some(specifier),
            Some(slash) => start = slash + 2,
        }
    }
    let end = specifier[start..]
        .find(['/', '@'])
        .map_or(specifier.len(), |at| start + at);
    Some(&specifier[..end])
}

/// Node's own modules (`isBuiltin` also takes their subpaths) and the keys every object inherits, which knip's
/// `engines[name]` lookup finds.
const BUILTINS: [&str; 42] = [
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
pub const OBJECT_KEYS: [&str; 12] = [
    "constructor",
    "hasOwnProperty",
    "isPrototypeOf",
    "propertyIsEnumerable",
    "toLocaleString",
    "toString",
    "valueOf",
    "__proto__",
    "__defineGetter__",
    "__defineSetter__",
    "__lookupGetter__",
    "__lookupSetter__",
];

pub const DEPENDENCY_LISTS: [&str; 4] = [
    "dependencies",
    "devDependencies",
    "peerDependencies",
    "optionalDependencies",
];

pub fn is_listed(manifest: &Value, name: &str) -> bool {
    let listed = |field: &&str| {
        manifest
            .get(*field)
            .and_then(Value::as_object)
            .is_some_and(|names| names.contains_key(name))
    };
    let engine = manifest.get("engines").and_then(|engines| engines.get(name));
    DEPENDENCY_LISTS.iter().any(listed) || engine.is_some_and(truthy)
}

/// knip's `_resolveModuleSync`: oxc-resolver with its options, then its fallback options on an error.
pub fn resolve(file_path: &str, base_path: &str) -> Option<String> {
    static RESOLVERS: OnceLock<(Resolver, Resolver)> = OnceLock::new();
    let (main, fallback) = RESOLVERS.get_or_init(|| {
        let options = |conditions: &[&str], tsconfig: bool| ResolveOptions {
            extensions: [
                ".js", ".mjs", ".cjs", ".jsx", ".ts", ".tsx", ".mts", ".cts", ".d.ts", ".d.mts", ".d.cts",
            ]
            .iter()
            .chain(&[".json", ".jsonc"])
            .map(|extension| extension.to_string())
            .collect(),
            extension_alias: [
                (".js", &[".js", ".ts", ".tsx", ".d.ts"][..]),
                (".jsx", &[".jsx", ".tsx"]),
                (".mjs", &[".mjs", ".mts", ".d.mts"]),
                (".cjs", &[".cjs", ".cts", ".d.cts"]),
            ]
            .iter()
            .map(|(from, to)| (from.to_string(), to.iter().map(|to| to.to_string()).collect()))
            .collect(),
            condition_names: conditions.iter().map(|name| name.to_string()).collect(),
            node_path: false,
            tsconfig: tsconfig.then_some(TsconfigDiscovery::Auto),
            ..ResolveOptions::default()
        };
        (
            Resolver::new(options(&["require", "import", "node", "default"], true)),
            Resolver::new(options(&["require", "import", "browser", "default"], false)),
        )
    });
    let path = |found: oxc_resolver::Resolution| found.full_path().to_string_lossy().replace('\\', "/");
    match main.resolve_file(base_path, file_path) {
        Ok(found) => Some(path(found)),
        Err(_) => fallback.resolve_file(base_path, file_path).ok().map(path),
    }
}
