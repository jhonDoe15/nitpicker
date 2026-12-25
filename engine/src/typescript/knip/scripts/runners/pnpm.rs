//! knip's `pnpm` and `pnpx` resolvers.
use super::super::command::{Arg, Context, Inputs, Overrides, args_after, copy, from_args, input, is_valid_binary};
use super::super::command::{strip_version, text_input, to_word_args, values, with};
use super::super::table::manager_commands;
use super::super::text::parse_args::{Options, parse_args};
use super::npm::child_args;
use super::{Js, command_option, expand_script, is_script, packages};
use serde_json::json;

const RECURSIVE: [&str; 3] = ["recursive", "multi", "m"];

pub fn pnpm(binary: &str, words: &[Arg], context: &Context) -> Option<Inputs> {
    let booleans = &[
        "aggregate-output",
        "if-present",
        "parallel",
        "recursive",
        "reverse",
        "shell-mode",
        "silent",
        "stream",
    ];
    let aliases: &[(&str, &[&str])] = &[
        ("recursive", &["r"]),
        ("silent", &["s"]),
        ("shell-mode", &["c"]),
        ("filter", &["F"]),
    ];
    let parsed = parse_args(
        &values(words),
        &Options {
            boolean: booleans,
            alias: aliases,
            double_dash: true,
            ..Options::default()
        },
    )?;
    let positionals = parsed.get("_").flat();
    let command = positionals.first().cloned().unwrap_or(Js::Undefined);
    if command.is("dlx") {
        let rest: Vec<Arg> = words.iter().filter(|word| word.value() != "dlx").map(copy).collect();
        return dlx(&rest, context);
    }
    if RECURSIVE.iter().any(|name| command.is(name)) {
        return pnpm(binary, &args_after(words, command.text()?), context);
    }
    if parsed.get("filter").truthy() && !parsed.get("recursive").truthy() {
        return Some(Vec::new());
    }
    let child = child_args(&parsed, words, context)?;
    if command.is("exec") {
        if !child.is_empty() {
            return Some(child);
        }
        let rest = &positionals[1.min(positionals.len())..];
        if rest.len() == 1 {
            return from_args(&[Arg::Text(rest[0].string()?)], context, Overrides::default());
        }
        return from_args(&to_word_args(rest, words)?, context, Overrides::default());
    }
    if command.is("run") {
        let script = positionals.get(1).cloned().unwrap_or(Js::Undefined);
        if script.truthy() && is_script(context, &script) {
            return Some(expand_script(&script, args_after(words, script.text()?), context)?.unwrap_or(child));
        }
        return Some(child);
    }
    if is_script(context, &command) {
        return Some(expand_script(&command, args_after(words, command.text()?), context)?.unwrap_or(child));
    }
    if command
        .text()
        .is_some_and(|name| manager_commands("pnpm").iter().any(|known| known == name))
    {
        return Some(child);
    }
    if command.truthy() && is_valid_binary(&command.string()?) {
        return Some(vec![input("binary", &command)?]);
    }
    Some(Vec::new())
}

/// `resolveDlx` of the pnpx resolver.
pub fn dlx(words: &[Arg], context: &Context) -> Option<Inputs> {
    let aliases: &[(&str, &[&str])] = &[("package", &["p"]), ("shell-mode", &["c"])];
    let parsed = parse_args(
        &values(words),
        &Options {
            boolean: &["silent"],
            alias: aliases,
            ..Options::default()
        },
    )?;
    let package = parsed.get("_").flat().first().cloned().unwrap_or(Js::Undefined);
    let mut inputs = Vec::new();
    if package.truthy() {
        inputs.extend(dependency_inputs(package.text()?));
    }
    for id in packages(&parsed)? {
        inputs.extend(dependency_inputs(&id));
    }
    inputs.extend(command_option(&parsed.get("shell-mode"), context)?);
    Some(inputs)
}

fn dependency_inputs(specifier: &str) -> Inputs {
    let dependency = with(
        text_input("dependency", &strip_version(specifier)),
        "optional",
        json!(true),
    );
    match catalog_reference(specifier) {
        Some((name, catalog)) => {
            vec![
                dependency,
                json!({ "type": "catalog", "specifier": name, "catalogName": catalog }),
            ]
        }
        None => vec![dependency],
    }
}

/// `getCatalogReference` of knip: `name@catalog:` or `name@catalog:<catalog>`.
fn catalog_reference(specifier: &str) -> Option<(String, String)> {
    let at = specifier.rfind("@catalog:").filter(|&at| at > 0)?;
    let name = &specifier[..at];
    if package_name(name).as_deref() != Some(name) {
        return None;
    }
    let catalog = &specifier[at + "@catalog:".len()..];
    Some((
        name.to_string(),
        if catalog.is_empty() { "default" } else { catalog }.to_string(),
    ))
}

/// `getPackageNameFromModuleSpecifier` of knip.
pub fn package_name(specifier: &str) -> Option<String> {
    let bytes = specifier.as_bytes();
    let name_start = |c: u8| c.is_ascii_alphanumeric();
    let starts = match bytes.first() {
        Some(b'@') => bytes
            .get(1)
            .is_some_and(|&c| name_start(c) || matches!(c, b'.' | b'_' | b'~')),
        Some(&c) => name_start(c),
        None => false,
    };
    if !starts {
        return None;
    }
    let mut start = 0;
    if bytes[0] == b'@' {
        match specifier[1..].find('/') {
            None => return Some(specifier.to_string()),
            Some(slash) => start = slash + 2,
        }
    }
    let end = specifier[start..]
        .find(['/', '@'])
        .map_or(specifier.len(), |at| at + start);
    Some(specifier[..end].to_string())
}
