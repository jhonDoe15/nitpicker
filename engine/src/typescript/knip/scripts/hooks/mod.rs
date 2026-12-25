//! The functions in knip plugins' `args`, ported one by one. Each port names the digest of the knip function it
//! follows; a function with another digest (a knip upgrade) is not run, so its script is left to knip.
mod inputs;

pub use inputs::resolve_inputs;

use super::text::js::{Js, join};
use super::text::parse_args::{Options, parse_args};

pub const PORTED: [(&str, &str, &str); 24] = [
    ("args", "c8", "fn:d9fb0cd357050924"),
    ("args", "node", "fn:0c4aa96f5b1ec6bd"),
    ("args", "playwright", "fn:2f4baea452b75889"),
    ("args", "playwright-test", "fn:2f4baea452b75889"),
    ("args", "relay", "fn:718e1e4a5ed7f0ff"),
    ("args", "rollup", "fn:f45b1e3175bdb95b"),
    ("args", "tsdown", "fn:3b54715cb05143b3"),
    ("args", "tsx", "fn:29d827c216880059"),
    ("fromArgs", "c8", "fn:889f25ccbf2a1d6b"),
    ("fromArgs", "dotenv", "fn:9b4967311df7a427"),
    ("fromArgs", "nx", "fn:6181fc9348d5b621"),
    ("config", "typescript", "fn:2c43b224b870450c"),
    ("resolveInputs", "borp", "fn:6c27fe1b812b2920"),
    ("resolveInputs", "eslint", "fn:ea0b46fb6508fffc"),
    ("resolveInputs", "mocha", "fn:9bff32b6a0355072"),
    ("resolveInputs", "next", "fn:2365730dd935a574"),
    ("resolveInputs", "prisma", "fn:53ec908afd14b148"),
    ("resolveInputs", "react-email", "fn:d96207b99579dfc9"),
    ("resolveInputs", "stryker", "fn:4bf86e95b3bfdbe9"),
    ("resolveInputs", "tailwind", "fn:2ad87bd55f1fc310"),
    ("resolveInputs", "tsd", "fn:7cc7dd6d8395dd88"),
    ("resolveInputs", "tsdown", "fn:5def46aeae57d9e6"),
    ("resolveInputs", "vitest", "fn:fdaa68986b18926f"),
    ("resolveInputs", "webpack", "fn:eeac23a398331845"),
];

pub fn is_ported(kind: &str, plugin: &str, digest: &str) -> bool {
    PORTED.contains(&(kind, plugin, digest))
}

/// `args.args(values)`.
pub fn args(plugin: &str, digest: &str, values: &[String]) -> Option<Vec<String>> {
    if !is_ported("args", plugin, digest) {
        return None;
    }
    let keep = |drop: &dyn Fn(&str) -> bool| values.iter().filter(|arg| !drop(arg)).cloned().collect();
    Some(match plugin {
        "c8" => keep(&|arg| arg == "check-coverage"),
        "node" => keep(&is_builtin_test_reporter),
        "playwright" | "playwright-test" => keep(&|arg| arg == "install" || arg == "test"),
        "tsx" => keep(&|arg| arg == "watch"),
        "relay" => {
            let first = parse_args(values, &Options::default())?
                .get("_")
                .flat()
                .into_iter()
                .next();
            let mut args = vec!["-c".to_string()];
            args.extend(first.and_then(|first| first.text().map(str::to_string)));
            args
        }
        "rollup" => rollup(values),
        _ => tsdown(values),
    })
}

fn is_builtin_test_reporter(arg: &str) -> bool {
    ["--test-reporter=", "--test-reporter "].iter().any(|prefix| {
        arg.match_indices(prefix).any(|(at, _)| {
            let rest = &arg[at + prefix.len()..];
            ["spec", "tap", "dot", "junit", "lcov"]
                .iter()
                .any(|name| rest.starts_with(name))
        })
    })
}

fn rollup(values: &[String]) -> Vec<String> {
    let bare_config =
        |index: usize| values[index] == "--config" && values.get(index + 1).is_none_or(|next| next.starts_with('-'));
    (0..values.len())
        .filter(|&index| !bare_config(index))
        .map(|index| match values[index].strip_prefix("--watch.onEnd") {
            Some(rest) => format!("--_exec{rest}"),
            None => values[index].clone(),
        })
        .collect()
}

fn tsdown(values: &[String]) -> Vec<String> {
    if values
        .first()
        .is_some_and(|first| first == "create" || first == "migrate")
    {
        return Vec::new();
    }
    let mut kept = Vec::new();
    for (index, arg) in values.iter().enumerate() {
        let previous = index.checked_sub(1).map(|at| values[at].as_str());
        if previous == Some("--sourcemap") && (arg == "inline" || arg == "hidden") {
            continue;
        }
        if previous != Some("--watch") || arg.starts_with('-') {
            kept.push(arg.clone());
        }
    }
    kept
}

/// `args.fromArgs(parsed, args)`: the values read again as a command.
pub fn from_args(plugin: &str, digest: &str, parsed: &Js, args: &[String]) -> Option<Vec<Js>> {
    if !is_ported("fromArgs", plugin, digest) {
        return None;
    }
    let positionals = parsed.get("_").flat();
    let first = positionals.first().cloned().unwrap_or(Js::Undefined);
    let after = parsed.get("--");
    let texts = |items: &[String]| items.iter().map(|item| Js::Text(item.clone())).collect::<Vec<_>>();
    Some(match plugin {
        "c8" if first.truthy() => texts(&args_from(args, &first)),
        "c8" => {
            if matches!(after, Js::Undefined) {
                Vec::new()
            } else {
                after.flat()
            }
        }
        "dotenv" if first.truthy() => texts(&args_from(args, &first)),
        "dotenv" => {
            let items = after.flat();
            if matches!(after, Js::Undefined) || items.is_empty() {
                return Some(Vec::new());
            }
            let quoted: Option<Vec<String>> = items
                .iter()
                .map(|item| {
                    item.text().map(|text| {
                        if text.contains(' ') {
                            format!("\"{text}\"")
                        } else {
                            text.into()
                        }
                    })
                })
                .collect();
            vec![Js::Text(quoted?.join(" "))]
        }
        _ if first.is("exec") => {
            let rest = positionals[1..].to_vec();
            if matches!(after, Js::Undefined) {
                rest
            } else {
                [rest, after.flat()].concat()
            }
        }
        _ => Vec::new(),
    })
}

fn args_from(args: &[String], from: &Js) -> Vec<String> {
    let start = args
        .iter()
        .position(|arg| from.is(arg))
        .unwrap_or(args.len().saturating_sub(1));
    args[start..].to_vec()
}

/// The `[project, path => ...]` config of the typescript plugin.
pub fn config_path(plugin: &str, digest: &str, path: &str) -> Option<String> {
    if !is_ported("config", plugin, digest) {
        return None;
    }
    Some(if path.ends_with(".json") {
        path.to_string()
    } else {
        join(path, "tsconfig.json")
    })
}
