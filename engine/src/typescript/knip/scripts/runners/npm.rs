//! knip's `npm` and `npx` resolvers.
use super::super::command::{Arg, Context, Inputs, Overrides, args_after, args_from, from_args, is_internal};
use super::super::command::{text_input, values, with};
use super::super::text::parse_args::{Options, parse_args};
use super::{command_option, expand_script, is_script, packages, stripped};
use serde_json::json;

pub fn npm(words: &[Arg], context: &Context) -> Option<Inputs> {
    let parsed = parse_args(
        &values(words),
        &Options {
            double_dash: true,
            ..Options::default()
        },
    )?;
    let positionals = parsed.get("_").flat();
    let command = positionals.first().cloned().unwrap_or(super::Js::Undefined);
    let script = positionals.get(1).cloned().unwrap_or(super::Js::Undefined);
    let child = child_args(&parsed, words, context)?;
    if command.is("exec") {
        return Some(child);
    }
    if command.is("run") && is_script(context, &script) {
        return Some(expand_script(&script, args_after(words, "--"), context)?.unwrap_or(child));
    }
    Some(Vec::new())
}

/// `parsed['--']` read as a command of known binaries only.
pub fn child_args(parsed: &super::Js, words: &[Arg], context: &Context) -> Option<Inputs> {
    if !matches!(parsed.get("--"), super::Js::List(items) if !items.is_empty()) {
        return Some(Vec::new());
    }
    from_args(
        &args_after(words, "--"),
        context,
        Overrides {
            known_bins_only: Some(true),
            ..Overrides::default()
        },
    )
}

pub fn npx(words: &[Arg], context: &Context) -> Option<Inputs> {
    let aliases: &[(&str, &[&str])] = &[
        ("yes", &["y"]),
        ("no", &["no-install"]),
        ("package", &["p"]),
        ("call", &["c"]),
    ];
    let options = Options {
        boolean: &["yes", "no", "quiet"],
        alias: aliases,
        ..Options::default()
    };
    let parsed = parse_args(&values(words), &options)?;
    let package = parsed.get("_").flat().first().cloned().unwrap_or(super::Js::Undefined);
    let specifier = if package.truthy() {
        stripped(&package)?
    } else {
        String::new()
    };
    let packages = packages(&parsed)?;
    let command = command_option(&parsed.get("call"), context)?;
    let is_binary = !specifier.is_empty() && !package.text()?.contains('@') && !is_internal(&specifier);
    let kind = if is_binary { "binary" } else { "dependency" };
    let mut dependency = text_input(kind, &specifier);
    if !parsed.get("no").truthy() {
        dependency = with(dependency, "optional", json!(true));
    }
    let mut inputs = Vec::new();
    if !parsed.get("yes").truthy() {
        inputs.push(dependency);
    }
    for id in packages {
        inputs.push(with(
            text_input("dependency", &super::super::command::strip_version(&id)),
            "optional",
            json!(true),
        ));
    }
    inputs.extend(command);
    let rest = from_args(&args_from(words, &package), context, Overrides::default())?;
    inputs.extend(rest.into_iter().skip(1));
    Some(inputs)
}
