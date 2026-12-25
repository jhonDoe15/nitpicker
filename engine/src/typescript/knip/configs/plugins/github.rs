//! `resolveConfig` of knip's `github-actions` (workflow `run` steps, read with `knownBinsOnly`) and `github-action`
//! (the Node scripts of a JavaScript action manifest). Every shape where knip's code would throw is refused.
use super::{Options, truthy};
use crate::typescript::knip::scripts::{ScriptsOrigin, inputs_from_known_bins, text_join};
use regex::Regex;
use serde_json::{Value, json};
use std::sync::OnceLock;

pub const PORTED: [&str; 2] = ["github-action", "github-actions"];

pub fn resolve_config(plugin: &str, config: &Value, options: &Options) -> Option<Vec<Value>> {
    let scripts = action_dependencies(config, options)?;
    if plugin == "github-action" {
        return Some(action_inputs(scripts, options.cwd));
    }
    let mut inputs = workflow_inputs(config, options)?;
    inputs.extend(
        scripts
            .into_iter()
            .map(|id| json!({ "type": "entry", "specifier": id })),
    );
    Some(inputs)
}

/// `getActionDependencies`: the `pre`, `main` and `post` scripts of an `action.yml` that runs on Node.
fn action_dependencies(config: &Value, options: &Options) -> Option<Vec<String>> {
    let name = options.config_file.rsplit('/').next().unwrap_or_default();
    if name != "action.yml" && name != "action.yaml" {
        return Some(Vec::new());
    }
    let runs = config.get("runs").filter(|runs| !runs.is_null());
    let using = match runs.and_then(|runs| runs.get("using")) {
        None | Some(Value::Null) => return Some(Vec::new()),
        Some(Value::String(using)) => using,
        Some(_) => return None,
    };
    if !using.starts_with("node") {
        return Some(Vec::new());
    }
    let runs = runs?;
    let dir = dirname(options.config_file);
    let scripts = ["pre", "main", "post"]
        .iter()
        .filter_map(|key| runs.get(*key)?.as_str());
    Some(scripts.map(|script| text_join(&dir, script)).collect())
}

fn action_inputs(scripts: Vec<String>, cwd: &str) -> Vec<Value> {
    let mut seen = Vec::new();
    let mut inputs = Vec::new();
    for script in scripts {
        if seen.contains(&script) {
            continue;
        }
        let path = relative_absolute(cwd, &script);
        inputs.push(if path.starts_with("dist/") || path.starts_with("build/") {
            json!({ "type": "project", "specifier": format!("!{path}") })
        } else {
            json!({ "type": "entry", "specifier": path })
        });
        seen.push(script);
    }
    inputs
}

fn workflow_inputs(config: &Value, options: &Options) -> Option<Vec<Value>> {
    let root = options.cwd;
    let monorepo = options.origin.manifest.get("workspaces").is_some()
        || std::path::Path::new(root).join("pnpm-workspace.yaml").exists();
    let config_dir = dirname(options.config_file);
    let mut inputs = Vec::new();
    let mut jobs = Vec::new();
    find_by_key_deep(config, "steps", &mut jobs);
    for job in jobs {
        let Some(Value::Array(steps)) = job.get("steps") else {
            continue;
        };
        let path = checkout_path(steps)?;
        for step in steps {
            if step.is_null() {
                return None;
            }
            let working = match step.get("working-directory") {
                Some(Value::String(dir)) if !dir.is_empty() => Some(dir.as_str()),
                Some(value) if truthy(value) => return None,
                _ => None,
            };
            let dir = match (path.filter(|path| !path.is_empty()), working) {
                (Some(path), Some(working)) => text_join(root, &relative(working, path)?),
                (_, Some(working)) => text_join(root, working),
                _ => text_join(root, "."),
            };
            let run = match step.get("run") {
                Some(Value::String(run)) if !run.is_empty() => run,
                Some(value) if truthy(value) => return None,
                _ => continue,
            };
            if monorepo && dir.trim_end_matches('/') != root {
                return None;
            }
            let action_path = relative_absolute(&dir, &config_dir);
            if action_path.contains('$') {
                return None;
            }
            let replacement = if action_path.is_empty() {
                ".".to_string()
            } else {
                format!("./{action_path}")
            };
            let run = action_path_variable().replace_all(run, replacement.as_str());
            let origin = ScriptsOrigin {
                dir: options.origin.dir,
                manifest: options.origin.manifest,
                containing_file: options.origin.containing_file.clone(),
            };
            for mut input in inputs_from_known_bins(&[json!(run)], &origin)? {
                if let (Some(path), None) = (path.filter(|path| !path.is_empty()), working)
                    && input["type"] == "deferResolveEntry"
                {
                    let specifier = input["specifier"].as_str()?;
                    input["specifier"] = json!(relative_absolute(&text_join(&dir, path), &text_join(root, specifier)));
                }
                if options.production {
                    input["optional"] = json!(true);
                }
                input["dir"] = json!(dir);
                inputs.push(input);
            }
        }
    }
    Some(inputs)
}

/// `with.path` of the first `actions/checkout@…` step that checks out this repository; `None` where `find` throws.
fn checkout_path(steps: &[Value]) -> Option<Option<&str>> {
    for step in steps {
        let uses = match step {
            Value::Null => return None,
            Value::Object(fields) => match fields.get("uses") {
                None | Some(Value::Null) => continue,
                Some(Value::String(uses)) => uses,
                Some(_) => return None,
            },
            _ => continue,
        };
        let with = step.get("with").filter(|with| with.is_object());
        let path = with.and_then(|with| with.get("path")).and_then(Value::as_str);
        let repository = with.and_then(|with| with.get("repository"));
        if uses.starts_with("actions/checkout@") && path.is_some() && !repository.is_some_and(truthy) {
            return Some(path);
        }
    }
    Some(None)
}

/// `findByKeyDeep`: every object holding `key`, depth first, in `Object.values` order.
fn find_by_key_deep<'a>(value: &'a Value, key: &str, found: &mut Vec<&'a Value>) {
    match value {
        Value::Object(fields) => {
            if fields.contains_key(key) {
                found.push(value);
            }
            fields.values().for_each(|value| find_by_key_deep(value, key, found));
        }
        Value::Array(items) => items.iter().for_each(|item| find_by_key_deep(item, key, found)),
        _ => {}
    }
}

fn action_path_variable() -> &'static Regex {
    static PATTERN: OnceLock<Regex> = OnceLock::new();
    const SPACE: &str =
        r"[\t\n\x0B\f\r \x{a0}\x{1680}\x{2000}-\x{200a}\x{2028}\x{2029}\x{202f}\x{205f}\x{3000}\x{feff}]";
    PATTERN.get_or_init(|| {
        let expression = format!(r"\$\{{\{{{SPACE}*github\.action_path{SPACE}*\}}\}}");
        Regex::new(&format!(
            r"{expression}|\$\{{GITHUB_ACTION_PATH\}}|\$GITHUB_ACTION_PATH"
        ))
        .expect("pattern")
    })
}

fn dirname(path: &str) -> String {
    match path.rfind('/') {
        Some(0) => "/".to_string(),
        Some(at) => path[..at].to_string(),
        None => ".".to_string(),
    }
}

/// knip's `relative` of two paths that may be relative to the process directory: `None` when the answer would
/// depend on that directory.
fn relative(from: &str, to: &str) -> Option<String> {
    if let Some(fast) = relative_fast(from, to) {
        return Some(fast);
    }
    let (from, to) = match (from.starts_with('/'), to.starts_with('/')) {
        (true, true) => (from.to_string(), to.to_string()),
        (false, false) => {
            let (from, to) = (text_join("/c", from), text_join("/c", to));
            let inside = |path: &str| path == "/c" || path == "/c/" || path.starts_with("/c/");
            if !inside(&from) || !inside(&to) {
                return None;
            }
            (from, to)
        }
        _ => return None,
    };
    let answer = posix_relative(&from, &to);
    Some(if answer.is_empty() { ".".to_string() } else { answer })
}

/// knip's `relative` of two absolute paths.
fn relative_absolute(from: &str, to: &str) -> String {
    relative_fast(from, to).unwrap_or_else(|| {
        let answer = posix_relative(from, to);
        if answer.is_empty() { ".".to_string() } else { answer }
    })
}

fn relative_fast(from: &str, to: &str) -> Option<String> {
    let rest = to.strip_prefix(from)?;
    match rest.as_bytes().first() {
        None => Some(".".to_string()),
        Some(b'/') => Some(rest[1..].to_string()),
        _ => None,
    }
}

/// `path.posix.relative` of two absolute paths.
fn posix_relative(from: &str, to: &str) -> String {
    let resolve = |path: &str| {
        let joined = text_join(path, "");
        let trimmed = joined.trim_end_matches('/');
        if trimmed.is_empty() {
            "/".to_string()
        } else {
            trimmed.to_string()
        }
    };
    let (from, to) = (resolve(from), resolve(to));
    if from == to {
        return String::new();
    }
    let (from, to) = (from.as_bytes(), to.as_bytes());
    let (from_len, to_len) = (from.len() - 1, to.len() - 1);
    let length = from_len.min(to_len);
    let mut last_common: isize = -1;
    let mut index = 0;
    while index < length {
        let code = from[1 + index];
        if code != to[1 + index] {
            break;
        }
        if code == b'/' {
            last_common = index as isize;
        }
        index += 1;
    }
    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).to_string();
    if index == length {
        if to_len > length {
            if to[1 + index] == b'/' {
                return text(&to[2 + index..]);
            }
            if index == 0 {
                return text(&to[1..]);
            }
        } else if from_len > length {
            if from[1 + index] == b'/' {
                last_common = index as isize;
            } else if index == 0 {
                last_common = 0;
            }
        }
    }
    let mut out = String::new();
    let start = (1 + last_common + 1) as usize;
    for at in start..=from.len() {
        if at == from.len() || from[at] == b'/' {
            out.push_str(if out.is_empty() { ".." } else { "/.." });
        }
    }
    format!("{out}{}", text(&to[(1 + last_common) as usize..]))
}
