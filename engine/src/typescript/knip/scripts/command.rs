//! knip's `binaries/bash-parser.js` and `binaries/fallback.js`: the inputs one script adds, command by command.
//! Every function answers `None` where knip's answer is not known here, so the whole script is left to knip.
use super::plugin_args;
use super::runners;
use super::text::grammar::parse;
use super::text::js::{Js, dirname, is_prototype_key};
use super::text::parse_args::{Options, parse_args};
use super::text::shell::Command;
use crate::typescript::knip::table::plugins;
use regex::Regex;
use serde_json::{Value, json};
use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;
use std::sync::OnceLock;

pub type Inputs = Vec<Value>;

#[derive(Clone)]
pub struct Context<'a> {
    pub cwd: String,
    pub containing_file: String,
    pub manifest: &'a Value,
    pub known_bins_only: bool,
    pub expanded: Option<Rc<RefCell<Vec<String>>>>,
    /// Whether knip may see more workspaces than this one, so `getManifest` of another folder is not known here.
    pub monorepo: bool,
}

/// What `fromArgs` callers pass as `opts`.
#[derive(Default)]
pub struct Overrides {
    pub known_bins_only: Option<bool>,
    pub cwd: Option<String>,
    pub expanded: Option<Rc<RefCell<Vec<String>>>>,
}

#[derive(Clone)]
pub enum Arg {
    Text(String),
    Word { text: String, value: String },
}

impl Arg {
    pub fn value(&self) -> &str {
        match self {
            Arg::Text(text) | Arg::Word { value: text, .. } => text,
        }
    }
}

pub fn words_of(command: &Command) -> Vec<Arg> {
    command
        .suffix
        .iter()
        .map(|word| Arg::Word {
            text: word.text.clone(),
            value: word.value.clone(),
        })
        .collect()
}

pub fn values(words: &[Arg]) -> Vec<String> {
    words.iter().map(|word| word.value().to_string()).collect()
}

/// An input object of knip; a falsy specifier stays `null` (knip drops it), any other non-text one is refused.
pub fn input(kind: &str, specifier: &Js) -> Option<Value> {
    let specifier = match specifier {
        Js::Text(text) => json!(text),
        other if !other.truthy() => Value::Null,
        _ => return None,
    };
    Some(json!({ "type": kind, "specifier": specifier }))
}

pub fn text_input(kind: &str, specifier: &str) -> Value {
    json!({ "type": kind, "specifier": specifier })
}

pub fn with(mut input: Value, key: &str, value: Value) -> Value {
    input[key] = value;
    input
}

pub fn dependencies_from_script(script: &str, context: &Context) -> Option<Inputs> {
    if script.is_empty() {
        return Some(Vec::new());
    }
    process_script(script, context, &mut HashSet::new())
}

/// knip's `processScript`: the commands, then the command substitutions in order; `functions` holds the names of the
/// functions defined so far by this script and the substitutions read before, whose calls add nothing.
fn process_script(script: &str, context: &Context, functions: &mut HashSet<String>) -> Option<Inputs> {
    let parsed = parse(script)?;
    functions.extend(parsed.functions);
    let mut inputs = Vec::new();
    let mut expansions = Vec::new();
    for command in parsed.commands {
        let words = command
            .name
            .iter()
            .chain(command.prefix.iter().filter_map(|assignment| assignment.value.as_ref()));
        expansions.extend(
            words
                .chain(&command.suffix)
                .flat_map(|word| word.scripts.iter().cloned()),
        );
        if command
            .name
            .as_ref()
            .is_some_and(|name| functions.contains(&extract_binary(&name.value)))
        {
            continue;
        }
        inputs.extend(process_command(&command, context)?);
    }
    for inner in expansions {
        inputs.extend(process_script(&inner, context, functions)?);
    }
    Some(inputs)
}

/// `fromArgs` of knip: the arguments joined back into a script and read again.
pub fn from_args(args: &[Arg], context: &Context, overrides: Overrides) -> Option<Inputs> {
    let Some(first) = args.first() else {
        return Some(Vec::new());
    };
    if !is_valid_binary(first.value().split(' ').next().unwrap_or_default()) {
        return Some(Vec::new());
    }
    let parts: Vec<&str> = args
        .iter()
        .filter(|arg| arg.value() != "--")
        .map(|arg| match arg {
            Arg::Text(text) | Arg::Word { text, .. } => text.as_str(),
        })
        .collect();
    let mut nested = context.clone();
    nested.known_bins_only = overrides.known_bins_only.unwrap_or(false);
    if let Some(cwd) = overrides.cwd {
        nested.cwd = cwd;
    }
    if overrides.expanded.is_some() {
        nested.expanded = overrides.expanded;
    }
    dependencies_from_script(&parts.join(" "), &nested)
}

fn process_command(command: &Command, context: &Context) -> Option<Inputs> {
    let Some(name) = &command.name else {
        return Some(Vec::new());
    };
    let text = name.value.as_str();
    let binary = extract_binary(text);
    if binary.is_empty() || matches!(binary.as_str(), "." | "source" | "[") {
        return Some(Vec::new());
    }
    if binary.starts_with('-') || binary.starts_with("..") {
        return Some(Vec::new());
    }
    if is_prototype_key(&binary) {
        return None;
    }
    let words = words_of(command);
    if binary == "!" || binary == "test" {
        return from_args(&words, context, Overrides::default());
    }
    let node_options = node_options(command)?;
    if runners::is_runner(&binary) {
        return runners::resolve(&binary, &words, context);
    }
    if let Some(answer) = plugin_args::resolve(&binary, &words, context) {
        return Some([answer?, node_options].concat());
    }
    if binary == "cross-env" || binary == "retry-cli" {
        let rest: Vec<&str> = command
            .suffix
            .iter()
            .filter(|word| word.text != "--")
            .map(|w| w.text.as_str())
            .collect();
        let spawned = dependencies_from_script(&rest.join(" "), context)?;
        return Some([vec![text_input("binary", &binary)], spawned].concat());
    }
    if plugins().iter().any(|plugin| plugin.name == binary) {
        let mut inputs = fallback(&binary, &words, context)?;
        if context.known_bins_only {
            for input in &mut inputs {
                input["optional"] = json!(true);
            }
        }
        return Some([inputs, node_options].concat());
    }
    if context.known_bins_only && !text.starts_with('.') {
        return Some(Vec::new());
    }
    Some([fallback(&binary, &words, context)?, node_options].concat())
}

fn node_options(command: &Command) -> Option<Inputs> {
    let mut inputs = Vec::new();
    for assignment in command
        .prefix
        .iter()
        .filter(|assignment| assignment.name == "NODE_OPTIONS")
    {
        let Some(value) = assignment.value.as_ref().filter(|value| !value.value.is_empty()) else {
            continue;
        };
        let args: Vec<String> = value.value.split(' ').map(str::to_string).collect();
        let require = node_args(&args)?.get("require");
        if require.truthy() {
            for id in require.flat() {
                inputs.push(input("deferResolve", &id)?);
            }
        }
    }
    Some(inputs)
}

/// `parseNodeArgs` of knip.
pub fn node_args(args: &[String]) -> Option<Js> {
    let aliases: &[&str] = &["r", "loader", "experimental-loader", "test-reporter", "watch", "import"];
    parse_args(
        args,
        &Options {
            string: &["r"],
            alias: &[("require", aliases)],
            ..Options::default()
        },
    )
}

pub fn fallback(binary: &str, words: &[Arg], context: &Context) -> Option<Inputs> {
    let end_of_command = matches!(binary, "dotenvx" | "env-cmd" | "op");
    let options = Options {
        boolean: &["quiet", "verbose"],
        double_dash: end_of_command,
        ..Options::default()
    };
    let parsed = parse_args(&values(words), &options)?;
    let mut inputs = Vec::new();
    if binary.starts_with('.') || (binary.contains('/') && !binary.starts_with('/')) {
        inputs.push(text_input("entry", binary));
    } else if is_valid_binary(binary) {
        inputs.push(text_input("binary", binary));
    }
    let positionals = parsed.get("_").flat();
    if matches!(
        binary,
        "babel-node" | "esbuild" | "execa" | "jiti" | "oxnode" | "vite-node" | "zx"
    ) {
        inputs.push(input("deferResolve", positionals.first().unwrap_or(&Js::Undefined))?);
    }
    if matches!(parsed.get("--"), Js::List(items) if !items.is_empty()) {
        inputs.extend(from_args(&args_after(words, "--"), context, Overrides::default())?);
    }
    if binary == "concurrently" {
        for command in positionals {
            let Js::Text(command) = command else { return None };
            inputs.extend(from_args(&[Arg::Text(command)], context, Overrides::default())?);
        }
    }
    Some(inputs)
}

/// `argsAfter` of knip: the words after the first `token`, without `--` words.
pub fn args_after(words: &[Arg], token: &str) -> Vec<Arg> {
    let Some(at) = words.iter().position(|word| word.value() == token) else {
        return Vec::new();
    };
    words[at + 1..]
        .iter()
        .filter(|word| word.value() != "--")
        .map(copy)
        .collect()
}

/// `argsFrom` of knip: the words from the first one equal to `from` (strictly), or the last word when none is.
pub fn args_from(words: &[Arg], from: &Js) -> Vec<Arg> {
    let start = words.iter().position(|word| from.is(word.value()));
    let start = start.unwrap_or(words.len().saturating_sub(1));
    words[start..].iter().map(copy).collect()
}

pub fn copy(arg: &Arg) -> Arg {
    match arg {
        Arg::Text(text) => Arg::Text(text.clone()),
        Arg::Word { text, value } => Arg::Word {
            text: text.clone(),
            value: value.clone(),
        },
    }
}

/// `toWordArgs` of knip: each value as the next word with that value, or as a plain text.
pub fn to_word_args(values: &[Js], words: &[Arg]) -> Option<Vec<Arg>> {
    let mut args = Vec::new();
    let mut cursor = 0;
    for value in values {
        let text = value.string()?;
        match words[cursor.min(words.len())..]
            .iter()
            .position(|word| word.value() == text)
        {
            Some(offset) => {
                args.push(copy(&words[cursor + offset]));
                cursor += offset + 1;
            }
            None => args.push(Arg::Text(text)),
        }
    }
    Some(args)
}

pub fn is_valid_binary(text: &str) -> bool {
    !text.contains(['*', ':', '!', '(', ')'])
}

pub fn strip_version(specifier: &str) -> String {
    static PATTERN: OnceLock<Regex> = OnceLock::new();
    let pattern = PATTERN.get_or_init(|| Regex::new(r"(\S+)@.*").expect("version pattern"));
    pattern.replacen(specifier, 1, "$1").into_owned()
}

pub fn extract_binary(command: &str) -> String {
    static NPM_BIN: OnceLock<Regex> = OnceLock::new();
    static NODE_MODULES: OnceLock<Regex> = OnceLock::new();
    let node_modules = NODE_MODULES.get_or_init(|| Regex::new(r"(?:\.{0,2}/)*node_modules/").expect("pattern"));
    let stripped = node_modules.replacen(command, 1, "");
    let stripped = stripped.strip_prefix(".bin/").unwrap_or(&stripped);
    let npm_bin = NPM_BIN.get_or_init(|| Regex::new(r"\$\(npm bin\)/([A-Za-z0-9_]+)").expect("pattern"));
    strip_version(&npm_bin.replacen(stripped, 1, "$1"))
}

/// `isInternal` of knip for a specifier.
pub fn is_internal(id: &str) -> bool {
    (id.starts_with('.') || id.starts_with('/')) && !id.contains("node_modules")
}

/// The `dir` option knip adds when the script runs in another directory than its `package.json`.
pub fn dir_option(context: &Context) -> Option<String> {
    (dirname(&context.containing_file) != context.cwd).then(|| context.cwd.clone())
}
