//! knip's `bun`, `bunx`/`nubx` and `nub` resolvers. `bun <file>` resolves the file on disk as knip's `_resolveSync`
//! does (oxc-resolver with knip's extensions, no tsconfig).
use super::super::command::{Arg, Context, Inputs, Overrides, args_after, args_from, copy, from_args, is_internal};
use super::super::command::{strip_version, text_input, values, with};
use super::super::table::manager_commands;
use super::super::text::js::join;
use super::super::text::parse_args::{Options, parse_args};
use super::{Js, command_option, expand_script, is_script, packages};
use oxc_resolver::{ResolveOptions, Resolver};
use serde_json::json;
use std::sync::OnceLock;

pub fn bun(name: &str, words: &[Arg], context: &Context) -> Option<Inputs> {
    let binary = text_input("binary", name);
    let parsed = parse_args(
        &values(words),
        &Options {
            string: &["cwd"],
            ..Options::default()
        },
    )?;
    let positionals = parsed.get("_").flat();
    let command = positionals.first().cloned().unwrap_or(Js::Undefined);
    let script = positionals.get(1).cloned().unwrap_or(Js::Undefined);
    if command.is("x") {
        let rest: Vec<Arg> = words.iter().filter(|word| word.value() != "x").map(copy).collect();
        return Some([vec![binary], resolve_x(&rest, context)?].concat());
    }
    let expanded = if command.is("run") && is_script(context, &script) {
        Some(&script)
    } else {
        is_script(context, &command).then_some(&command)
    };
    if let Some(name) = expanded {
        let expanded = expand_script(name, args_after(words, name.text()?), context)?.unwrap_or_default();
        return Some([vec![binary], expanded].concat());
    }
    if !command.is("run")
        && command
            .text()
            .is_some_and(|name| manager_commands("bun").iter().any(|known| known == name))
    {
        return Some(vec![binary]);
    }
    let file = if command.is("run") { &script } else { &command };
    if !file.truthy() {
        return Some(vec![binary]);
    }
    let file = file.text()?;
    let dir = match parsed.get("cwd") {
        Js::Text(cwd) if !cwd.is_empty() => Some(join(&context.cwd, &cwd)),
        cwd if cwd.truthy() => return None,
        _ => None,
    };
    let base = dir.clone().unwrap_or_else(|| context.cwd.clone());
    let target = if file.starts_with('/') {
        file.to_string()
    } else {
        join(&base, file)
    };
    if let Some(found) = resolve_sync(&target, &base) {
        return Some(vec![binary, text_input("entry", &found)]);
    }
    if !command.is("run") {
        let rest = from_args(
            words,
            context,
            Overrides {
                cwd: dir,
                ..Overrides::default()
            },
        )?;
        return Some([vec![binary], rest].concat());
    }
    let mut input = with(text_input("binary", file), "optional", json!(true));
    if let Some(dir) = dir {
        input = with(input, "dir", json!(dir));
    }
    Some(vec![binary, input])
}

/// knip's `_resolveSync`: oxc-resolver from the folder `base`, with knip's default extensions and JSON, no tsconfig.
fn resolve_sync(specifier: &str, base: &str) -> Option<String> {
    static RESOLVER: OnceLock<Resolver> = OnceLock::new();
    let resolver = RESOLVER.get_or_init(|| {
        let extensions = [
            ".js", ".mjs", ".cjs", ".jsx", ".ts", ".tsx", ".mts", ".cts", ".json", ".jsonc",
        ];
        Resolver::new(ResolveOptions {
            extensions: extensions.iter().map(|extension| extension.to_string()).collect(),
            condition_names: ["require", "import", "node", "default"]
                .iter()
                .map(|name| name.to_string())
                .collect(),
            node_path: false,
            ..ResolveOptions::default()
        })
    });
    let found = resolver.resolve(base, specifier).ok()?;
    Some(found.full_path().to_string_lossy().replace('\\', "/"))
}

/// `resolveX` of the bunx resolver.
pub fn resolve_x(words: &[Arg], context: &Context) -> Option<Inputs> {
    let parsed = parse_args(
        &values(words),
        &Options {
            boolean: &["bun"],
            ..Options::default()
        },
    )?;
    let package = parsed.get("_").flat().first().cloned().unwrap_or(Js::Undefined);
    let specifier = if package.truthy() {
        strip_version(package.text()?)
    } else {
        String::new()
    };
    let packages = packages(&parsed)?;
    let command = command_option(&parsed.get("shell-mode"), context)?;
    let mut inputs = Vec::new();
    if !specifier.is_empty() {
        let is_binary = !package.text()?.contains('@') && !is_internal(&specifier);
        let kind = if is_binary { "binary" } else { "dependency" };
        inputs.push(with(text_input(kind, &specifier), "optional", json!(true)));
    }
    inputs.extend(packages.iter().map(|id| text_input("dependency", &strip_version(id))));
    inputs.extend(command);
    let rest = from_args(&args_from(words, &package), context, Overrides::default())?;
    inputs.extend(rest.into_iter().skip(1));
    Some(inputs)
}

pub fn nub(name: &str, words: &[Arg], context: &Context) -> Option<Inputs> {
    let binary = text_input("binary", name);
    let aliases: &[(&str, &[&str])] = &[("recursive", &["r"])];
    let options = Options {
        string: &["filter"],
        boolean: &["recursive"],
        alias: aliases,
        ..Options::default()
    };
    let parsed = parse_args(&values(words), &options)?;
    let positionals = parsed.get("_").flat();
    let command = positionals.first().cloned().unwrap_or(Js::Undefined);
    let script = positionals.get(1).cloned().unwrap_or(Js::Undefined);
    if ["x", "dlx", "exec"].iter().any(|runtime| command.is(runtime)) {
        let rest: Vec<Arg> = words
            .iter()
            .filter(|word| !command.is(word.value()))
            .map(copy)
            .collect();
        return Some([vec![binary], resolve_x(&rest, context)?].concat());
    }
    if parsed.get("recursive").truthy() || parsed.get("filter").truthy() {
        return Some(vec![binary]);
    }
    if command.is("run") || command.is("watch") {
        if !script.truthy() || is_script(context, &script) {
            return Some(vec![binary]);
        }
        return None;
    }
    let known = command
        .text()
        .is_some_and(|name| manager_commands("nub").iter().any(|known| known == name));
    if command.truthy() && (known || is_script(context, &command)) {
        return Some(vec![binary]);
    }
    let args = [vec![Arg::Text("node".to_string())], words.iter().map(copy).collect()].concat();
    Some([vec![binary], from_args(&args, context, Overrides::default())?].concat())
}
