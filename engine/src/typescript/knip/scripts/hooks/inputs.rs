//! The `resolveInputs` functions of knip plugins' `args`.
use super::super::command::{Context, Inputs, input, is_internal, text_input, with};
use super::super::text::js::{Js, is_prototype_key, join};
use super::is_ported;
use serde_json::{Value, json};

pub fn resolve_inputs(plugin: &str, digest: &str, parsed: &Js, context: &Context) -> Option<Inputs> {
    if !is_ported("resolveInputs", plugin, digest) {
        return None;
    }
    let positionals = parsed.get("_").flat();
    let first = positionals.first().cloned().unwrap_or(Js::Undefined);
    let second = positionals.get(1).cloned().unwrap_or(Js::Undefined);
    let optional = |id: &str| with(text_input("dependency", id), "optional", json!(true));
    let mut inputs = Vec::new();
    match plugin {
        "borp" => {
            for reporter in or_empty(parsed.get("reporter")).flat() {
                let reporter = reporter.string()?;
                let name = reporter.split(':').next().unwrap_or_default();
                if !["spec", "tap", "dot", "junit", "lcov", "gh"].contains(&name) {
                    inputs.push(text_input("deferResolve", name));
                }
            }
            for id in [positionals.clone(), or_empty(parsed.get("pattern")).flat()].concat() {
                inputs.push(text_input("entry", &id.string()?));
            }
        }
        "eslint" => {
            if parsed.get("inspect-config").truthy() {
                inputs.push(optional("@eslint/config-inspector"));
            }
            if parsed.get("format").truthy() {
                for formatter in parsed.get("format").flat() {
                    if ["html", "json-with-metadata", "json", "stylish"]
                        .iter()
                        .any(|name| formatter.is(name))
                    {
                        continue;
                    }
                    let formatter = formatter.text()?;
                    inputs.push(if is_internal(formatter) {
                        text_input("deferResolve", formatter)
                    } else {
                        text_input("dependency", &format!("eslint-formatter-{formatter}"))
                    });
                }
            }
        }
        "mocha" => inputs = mocha(parsed, &positionals, context)?,
        "next" if ["dev", "build", "start"].iter().any(|command| first.is(command)) && second.truthy() => {
            let config = join(second.text()?, "next.config");
            inputs.push(json!({ "type": "config", "specifier": config, "pluginName": "next" }));
        }
        "prisma" => {
            if let Js::Text(schema) = parsed.get("schema") {
                let path = if is_directory(context, &schema) {
                    join(&schema, "**/*.prisma")
                } else {
                    schema
                };
                inputs.push(text_input("entry", &path));
            }
        }
        "react-email" => {
            if ["build", "dev", "start"].iter().any(|command| first.is(command)) {
                let major = major(context.manifest, "react-email")?.unwrap_or(6);
                inputs.push(text_input(
                    "dependency",
                    if major >= 6 {
                        "@react-email/ui"
                    } else {
                        "@react-email/preview-server"
                    },
                ));
            }
            if parsed.get("dir").truthy() {
                inputs.push(text_input(
                    "entry",
                    &format!("{}/**/*.tsx", parsed.get("dir").string()?),
                ));
            }
        }
        "stryker" if first.is("run") && second.truthy() => {
            inputs.push(json!({ "type": "config", "specifier": second.text()?, "pluginName": "stryker" }));
        }
        "tailwind" if parsed.get("input").truthy() => {
            inputs.push(with(
                text_input("entry", parsed.get("input").text()?),
                "production",
                json!(true),
            ));
        }
        "tsd" => {
            for id in or_empty(parsed.get("files")).flat() {
                inputs.push(text_input("entry", &id.string()?));
            }
            if let Js::Text(first) = first {
                inputs.push(text_input("entry", &format!("{first}/**/*.test-d.{{ts,tsx}}")));
            }
        }
        "tsdown" => inputs = tsdown(parsed, &positionals)?,
        "vitest" => inputs = vitest(parsed)?,
        "webpack" => {
            inputs.push(text_input("dependency", "webpack-cli"));
            if first.is("serve") {
                inputs.push(text_input("dependency", "webpack-dev-server"));
            }
        }
        _ => {}
    }
    Some(inputs)
}

/// `value ?? []`.
fn or_empty(value: Js) -> Js {
    if matches!(value, Js::Undefined) {
        Js::List(Vec::new())
    } else {
        value
    }
}

fn is_directory(context: &Context, name: &str) -> bool {
    let path = if name.is_empty() {
        context.cwd.clone()
    } else {
        join(&context.cwd, name)
    };
    std::fs::metadata(path).is_ok_and(|meta| meta.is_dir())
}

/// `manifest.getMajor(name)`: `Some(None)` when the package is not listed or has no digits.
fn major(manifest: &Value, name: &str) -> Option<Option<u64>> {
    let range = ["dependencies", "devDependencies"].iter().find_map(|field| {
        manifest
            .get(field)
            .and_then(|deps| deps.get(name))
            .filter(|range| !range.is_null())
    });
    let Some(range) = range else { return Some(None) };
    let digits: String = range
        .as_str()?
        .chars()
        .skip_while(|c| !c.is_ascii_digit())
        .take_while(char::is_ascii_digit)
        .collect();
    if digits.is_empty() {
        Some(None)
    } else {
        digits.parse().ok().map(Some)
    }
}

fn mocha(parsed: &Js, positionals: &[Js], context: &Context) -> Option<Inputs> {
    let mut extensions = Vec::new();
    for value in or_empty(parsed.get("extension")).flat() {
        for part in value.string()?.split(',') {
            extensions.push(part.strip_prefix('.').unwrap_or(part).to_string());
        }
    }
    if extensions.is_empty() {
        extensions = ["js", "cjs", "mjs"]
            .iter()
            .map(|extension| (*extension).to_string())
            .collect();
    }
    let suffix = if extensions.len() == 1 {
        format!("*.{}", extensions[0])
    } else {
        format!("*.{{{}}}", extensions.join(","))
    };
    let recursive = if parsed.get("recursive").truthy() { "**/" } else { "" };
    let values = [
        positionals.to_vec(),
        or_empty(parsed.get("spec")).flat(),
        or_empty(parsed.get("file")).flat(),
    ]
    .concat();
    let mut inputs = Vec::new();
    for value in values {
        let value = value.string()?;
        inputs.push(if is_directory(context, &value) {
            text_input(
                "entry",
                &format!("{}/{recursive}{suffix}", value.strip_suffix('/').unwrap_or(&value)),
            )
        } else {
            text_input("entry", &value)
        });
    }
    for value in or_empty(parsed.get("ignore")).flat() {
        inputs.push(text_input("entry", &format!("!{}", value.string()?)));
    }
    Some(inputs)
}

fn tsdown(parsed: &Js, positionals: &[Js]) -> Option<Inputs> {
    let mut inputs = Vec::new();
    for id in [positionals.to_vec(), normalize_entry(&parsed.get("entry"))].concat() {
        inputs.push(with(
            with(input("entry", &id)?, "production", json!(true)),
            "allowIncludeExports",
            json!(true),
        ));
    }
    let deps = parsed.get("deps");
    for value in [
        deps.get("neverBundle"),
        deps.get("never-bundle"),
        parsed.get("external"),
    ] {
        for id in value.flat() {
            if let Js::Text(id) = id {
                inputs.push(with(text_input("dependency", &id), "optional", json!(true)));
            }
        }
    }
    if parsed.get("publint").truthy() {
        inputs.push(with(text_input("dependency", "publint"), "optional", json!(true)));
    }
    if parsed.get("attw").truthy() {
        inputs.push(with(
            text_input("dependency", "@arethetypeswrong/core"),
            "optional",
            json!(true),
        ));
    }
    Some(inputs)
}

fn normalize_entry(entry: &Js) -> Vec<Js> {
    match entry {
        _ if !entry.truthy() => Vec::new(),
        Js::Text(_) => vec![entry.clone()],
        Js::List(items) => items.iter().flat_map(normalize_entry).collect(),
        Js::Object(fields) => js_values(fields)
            .into_iter()
            .flat_map(super::super::text::js::Js::flat)
            .collect(),
        _ => Vec::new(),
    }
}

fn vitest(parsed: &Js) -> Option<Inputs> {
    let mut inputs = Vec::new();
    let optional = |id: &str| with(text_input("dependency", id), "optional", json!(true));
    if parsed.get("ui").truthy() {
        inputs.push(optional("@vitest/ui"));
    }
    let coverage = parsed.get("coverage");
    match &coverage {
        Js::Object(_) if coverage.get("provider").truthy() => {
            let provider = coverage.get("provider").string()?;
            inputs.push(text_input("dependency", &format!("@vitest/coverage-{provider}")));
        }
        _ if coverage.truthy() => inputs.push(optional("@vitest/coverage-v8")),
        _ => {}
    }
    if parsed.get("reporter").truthy() {
        const BUILT_IN: [&str; 15] = [
            "agent",
            "basic",
            "blob",
            "default",
            "dot",
            "github-actions",
            "hanging-process",
            "html",
            "json",
            "junit",
            "minimal",
            "tap",
            "tap-flat",
            "tree",
            "verbose",
        ];
        for reporter in parsed.get("reporter").flat() {
            let reporter = if let Js::List(items) = &reporter {
                items.first().cloned().unwrap_or(Js::Undefined)
            } else {
                reporter
            };
            if let Js::Text(reporter) = reporter
                && !BUILT_IN.contains(&reporter.as_str())
            {
                inputs.push(text_input("dependency", &reporter));
            }
        }
    }
    let environment = parsed.get("environment");
    if environment.truthy() && !environment.is("node") {
        let name = environment.string()?;
        if is_prototype_key(&name) {
            return None;
        }
        let specifier = match name.as_str() {
            "jsdom" | "happy-dom" => name.clone(),
            "edge-runtime" => "@edge-runtime/vm".to_string(),
            _ => format!("vitest-environment-{name}"),
        };
        inputs.push(text_input("dependency", &specifier));
    }
    let typecheck = parsed.get("typecheck");
    if matches!(typecheck, Js::Object(_)) && typecheck.get("checker").truthy() {
        let checker = typecheck.get("checker");
        let checker = checker.text()?;
        inputs.push(text_input(
            "dependency",
            if checker == "tsc" { "typescript" } else { checker },
        ));
    }
    Some(inputs)
}

/// `Object.values`: array-index keys first, ascending, then the others in insertion order.
fn js_values(fields: &[(String, Js)]) -> Vec<&Js> {
    let index = |name: &str| {
        let canonical = name == "0" || (!name.starts_with('0') && name.chars().all(|c| c.is_ascii_digit()));
        name.parse::<u64>()
            .ok()
            .filter(|&value| canonical && value < u64::from(u32::MAX))
    };
    let mut indexed: Vec<(u64, &Js)> = fields
        .iter()
        .filter_map(|(name, value)| index(name).map(|at| (at, value)))
        .collect();
    indexed.sort_by_key(|(at, _)| *at);
    let rest = fields
        .iter()
        .filter(|(name, _)| index(name).is_none())
        .map(|(_, value)| value);
    indexed.into_iter().map(|(_, value)| value).chain(rest).collect()
}
