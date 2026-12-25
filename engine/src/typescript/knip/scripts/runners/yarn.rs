//! knip's `yarn` resolver. `--cwd` runs in another folder of the same workspace (knip's `getManifest` answers this
//! workspace's manifest for it unless more workspaces may exist); `--top-level` reads the root's manifest and is left
//! to knip.
use super::super::command::{Arg, Context, Inputs, Overrides, args_after, args_from, copy, from_args, input};
use super::super::command::{strip_version, text_input, to_word_args, values, with};
use super::super::table::manager_commands;
use super::super::text::js::join;
use super::super::text::parse_args::{Options, parse_args};
use super::npm::child_args;
use super::{Js, expand_script_in, is_script, optional, packages};
use serde_json::json;

pub fn yarn(words: &[Arg], context: &Context) -> Option<Inputs> {
    let options = Options {
        boolean: &["top-level"],
        string: &["cwd"],
        double_dash: true,
        ..Options::default()
    };
    let parsed = parse_args(&values(words), &options)?;
    if parsed.get("top-level").truthy() {
        return None;
    }
    let dir = match parsed.get("cwd") {
        Js::Text(cwd) if !cwd.is_empty() && !context.monorepo => Some(join(&context.cwd, &cwd)),
        cwd if cwd.truthy() => return None,
        _ => None,
    };
    let positionals = parsed.get("_").flat();
    let command = positionals.first().cloned().unwrap_or(Js::Undefined);
    let binary = positionals.get(1).cloned().unwrap_or(Js::Undefined);
    if !command.truthy() && !binary.truthy() {
        return Some(Vec::new());
    }
    let child = child_args(&parsed, words, context)?;
    if command.is("run") {
        if is_script(context, &binary) {
            let expanded = expand_script_in(&binary, args_after(words, binary.text()?), context, dir.clone())?;
            return Some(expanded.unwrap_or(child));
        }
        let mut bin = with(input("binary", &binary)?, "optional", json!(true));
        if let Some(dir) = &dir {
            bin = with(bin, "dir", json!(dir));
        }
        return Some([vec![bin], child].concat());
    }
    if command.is("node") {
        return from_args(&to_word_args(&positionals, words)?, context, Overrides::default());
    }
    if command.is("dlx") {
        let rest: Vec<Arg> = words.iter().filter(|word| word.value() != "dlx").map(copy).collect();
        return dlx(&rest, context);
    }
    if is_script(context, &command) {
        let expanded = expand_script_in(&command, args_after(words, command.text()?), context, dir.clone())?;
        return Some(expanded.unwrap_or(child));
    }
    if command
        .text()
        .is_some_and(|name| manager_commands("yarn").iter().any(|known| known == name))
    {
        return Some(child);
    }
    let elsewhere = || Overrides {
        cwd: dir.clone(),
        ..Overrides::default()
    };
    if command.is("exec") {
        let rest = args_from(words, &binary);
        if rest.len() == 1 {
            return from_args(&[Arg::Text(rest[0].value().to_string())], context, elsewhere());
        }
        return from_args(&rest, context, elsewhere());
    }
    from_args(&args_from(words, &command), context, elsewhere())
}

/// `resolveDlx` of the yarn resolver.
fn dlx(words: &[Arg], context: &Context) -> Option<Inputs> {
    let aliases: &[(&str, &[&str])] = &[("package", &["p"]), ("quiet", &["q"])];
    let parsed = parse_args(
        &values(words),
        &Options {
            boolean: &["quiet"],
            alias: aliases,
            ..Options::default()
        },
    )?;
    let positionals = parsed.get("_").flat();
    let package = positionals.first().cloned().unwrap_or(Js::Undefined);
    let specifier = if package.truthy() {
        strip_version(package.text()?)
    } else {
        String::new()
    };
    let mut inputs: Inputs = packages(&parsed)?
        .iter()
        .map(|id| text_input("dependency", &strip_version(id)))
        .collect();
    if !specifier.is_empty() {
        inputs.extend(from_args(
            &to_word_args(&positionals, words)?,
            context,
            Overrides::default(),
        )?);
    }
    Some(
        inputs
            .into_iter()
            .map(|input| {
                if matches!(input["type"].as_str(), Some("dependency" | "binary")) {
                    optional(input)
                } else {
                    input
                }
            })
            .collect(),
    )
}
