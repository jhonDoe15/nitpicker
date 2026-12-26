//! knip's `binaries/resolvers`: package managers and other commands that run further commands or scripts.
mod bun;
mod npm;
mod pnpm;
mod yarn;

use super::command::{Arg, Context, Inputs, Overrides, copy, from_args, text_input};
use super::text::js::Js;
use serde_json::Value;
use std::cell::RefCell;
use std::rc::Rc;

pub fn is_runner(binary: &str) -> bool {
    matches!(
        binary,
        "bun" | "bunx" | "nub" | "nubx" | "find" | "npm" | "npx" | "pnpm" | "pn" | "pnpx" | "pnx" | "yarn"
    )
}

pub fn resolve(binary: &str, words: &[Arg], context: &Context) -> Option<Inputs> {
    match binary {
        "bun" => bun::bun(binary, words, context),
        "bunx" | "nubx" => bun::resolve_x(words, context),
        "nub" => bun::nub(binary, words, context),
        "find" => find(binary, words, context),
        "npm" => npm::npm(words, context),
        "npx" => npm::npx(words, context),
        "pnpm" | "pn" => pnpm::pnpm(binary, words, context),
        "pnpx" | "pnx" => pnpm::dlx(words, context),
        _ => yarn::yarn(words, context),
    }
}

fn find(binary: &str, words: &[Arg], context: &Context) -> Option<Inputs> {
    if let Some(at) = words
        .iter()
        .position(|word| matches!(word.value(), "-exec" | "-execdir"))
    {
        let command: Vec<Arg> = words[at + 1..]
            .iter()
            .take_while(|word| !matches!(word.value(), ";" | "\\;" | "+"))
            .filter(|word| word.value() != "{}")
            .map(copy)
            .collect();
        if !command.is_empty() {
            let inputs = from_args(&command, context, Overrides::default())?;
            return Some([vec![text_input("binary", binary)], inputs].concat());
        }
    }
    Some(vec![text_input("binary", binary)])
}

/// `manifest.scriptNames.has(name)`.
pub fn is_script(context: &Context, name: &Js) -> bool {
    let Js::Text(name) = name else { return false };
    context
        .manifest
        .get("scripts")
        .and_then(Value::as_object)
        .is_some_and(|scripts| scripts.contains_key(name))
}

/// `expandScript` of knip: the script `name` read again with the forwarded arguments; `Some(None)` where knip
/// answers `undefined`.
pub fn expand_script(name: &Js, forwarded: Vec<Arg>, context: &Context) -> Option<Option<Inputs>> {
    expand_script_in(name, forwarded, context, None)
}

/// `expandScript` with `opts.cwd`: the script read again as if it ran in `cwd`.
pub fn expand_script_in(name: &Js, args: Vec<Arg>, context: &Context, cwd: Option<String>) -> Option<Option<Inputs>> {
    let Js::Text(name) = name else { return Some(None) };
    if args.is_empty() {
        return Some(None);
    }
    let source = context.manifest.get("scripts").and_then(|scripts| scripts.get(name));
    let source = match source {
        Some(Value::String(text)) if !text.is_empty() => text.clone(),
        Some(Value::String(_) | Value::Null | Value::Bool(false)) | None => return Some(None),
        Some(Value::Number(number)) if number.as_f64() == Some(0.0) => return Some(None),
        Some(_) => return None,
    };
    let expanded = context
        .expanded
        .clone()
        .unwrap_or_else(|| Rc::new(RefCell::new(Vec::new())));
    if expanded.borrow().contains(name) {
        return Some(None);
    }
    expanded.borrow_mut().push(name.clone());
    let args = [vec![Arg::Text(source)], args].concat();
    from_args(
        &args,
        context,
        Overrides {
            expanded: Some(expanded),
            cwd,
            ..Overrides::default()
        },
    )
    .map(Some)
}

/// `stripVersionFromSpecifier` of a parsed value, which knip calls only on texts.
fn stripped(value: &Js) -> Option<String> {
    value.text().map(super::command::strip_version)
}

/// `parsed.package && !parsed.yes ? [parsed.package].flat() : []`, texts only.
fn packages(parsed: &Js) -> Option<Vec<String>> {
    if !parsed.get("package").truthy() || parsed.get("yes").truthy() {
        return Some(Vec::new());
    }
    parsed
        .get("package")
        .flat()
        .iter()
        .map(|id| id.text().map(str::to_string))
        .collect()
}

/// `fromArgs([value])` for an option value, which must be a text.
fn command_option(value: &Js, context: &Context) -> Option<Inputs> {
    if !value.truthy() {
        return Some(Vec::new());
    }
    from_args(&[Arg::Text(value.text()?.to_string())], context, Overrides::default())
}

fn optional(mut input: Value) -> Value {
    input["optional"] = Value::Bool(true);
    input
}
