//! knip's `yarn` resolver. `--top-level` and `--cwd` read another workspace's manifest, so they are left to knip.
use super::super::command::{Arg, Context, Inputs, Overrides, args_after, args_from, copy, from_args, input};
use super::super::command::{strip_version, text_input, to_word_args, values, with};
use super::super::table::manager_commands;
use super::super::text::parse_args::{Options, parse_args};
use super::npm::child_args;
use super::{Js, expand_script, is_script, optional, packages};
use serde_json::json;

pub fn yarn(words: &[Arg], context: &Context) -> Option<Inputs> {
    let options = Options { boolean: &["top-level"], string: &["cwd"], double_dash: true, ..Options::default() };
    let parsed = parse_args(&values(words), &options)?;
    if parsed.get("top-level").truthy() || parsed.get("cwd").truthy() {
        return None;
    }
    let positionals = parsed.get("_").flat();
    let command = positionals.first().cloned().unwrap_or(Js::Undefined);
    let binary = positionals.get(1).cloned().unwrap_or(Js::Undefined);
    if !command.truthy() && !binary.truthy() {
        return Some(Vec::new());
    }
    let child = child_args(&parsed, words, context)?;
    if command.is("run") {
        if is_script(context, &binary) {
            return Some(expand_script(&binary, args_after(words, binary.text()?), context)?.unwrap_or(child));
        }
        let bin = with(input("binary", &binary)?, "optional", json!(true));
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
        return Some(expand_script(&command, args_after(words, command.text()?), context)?.unwrap_or(child));
    }
    if command.text().is_some_and(|name| manager_commands("yarn").iter().any(|known| known == name)) {
        return Some(child);
    }
    if command.is("exec") {
        let rest = args_from(words, &binary);
        if rest.len() == 1 {
            return from_args(&[Arg::Text(rest[0].value().to_string())], context, Overrides::default());
        }
        return from_args(&rest, context, Overrides::default());
    }
    from_args(&args_from(words, &command), context, Overrides::default())
}

/// `resolveDlx` of the yarn resolver.
fn dlx(words: &[Arg], context: &Context) -> Option<Inputs> {
    let aliases: &[(&str, &[&str])] = &[("package", &["p"]), ("quiet", &["q"])];
    let parsed = parse_args(&values(words), &Options { boolean: &["quiet"], alias: aliases, ..Options::default() })?;
    let positionals = parsed.get("_").flat();
    let package = positionals.first().cloned().unwrap_or(Js::Undefined);
    let specifier = if package.truthy() { strip_version(package.text()?) } else { String::new() };
    let mut inputs: Inputs = packages(&parsed)?.iter().map(|id| text_input("dependency", &strip_version(id))).collect();
    if !specifier.is_empty() {
        inputs.extend(from_args(&to_word_args(&positionals, words)?, context, Overrides::default())?);
    }
    Some(
        inputs
            .into_iter()
            .map(
                |input| {
                    if matches!(input["type"].as_str(), Some("dependency" | "binary")) {
                        optional(input)
                    } else {
                        input
                    }
                },
            )
            .collect(),
    )
}
