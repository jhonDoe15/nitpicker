//! What the text of a file says without being parsed: whether it can reach a target. A file that only might counts as
//! one that does.
use super::facts::DEFAULT;
use super::modules::Modules;
use regex::Regex;
use std::collections::HashSet;
use std::sync::LazyLock;

/// White space and comments between two tokens.
const GAP: &str = r"(?:\s|/\*(?s:.)*?\*/|//[^\n]*\n)*";

fn pattern(written: &str) -> Regex {
    Regex::new(&written.replace('~', GAP)).expect("pattern")
}

static DECLARES: LazyLock<Regex> = LazyLock::new(|| pattern(r"\bdeclare~(?:global|module|namespace)\b"));
static IS_MODULE: LazyLock<Regex> = LazyLock::new(|| pattern(r"\b(?:import|export)\b"));
static WHOLE: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        r#"\b(?:import|export)\b~(?:(?:type|defer)\b~)?(?:[\w$]+~,~)?\*~(?:as\b~(?:[^\s"'/]+|"[^"]*"|'[^']*')~)?from~["']([^"'\n]*)["']"#,
    )
});
static LOADED: LazyLock<Regex> = LazyLock::new(|| pattern(r#"\b(?:import|require)~\(~["'`]([^"'`$\n]*)["'`]"#));
static BEGUN: LazyLock<Regex> = LazyLock::new(|| pattern(r#"\b(?:import|require)~\(~`([^`$\n]*)\$\{"#));
static GLOBBED: LazyLock<Regex> = LazyLock::new(|| pattern(r"\bimport~\.~meta\b"));
static DEFAULT_IMPORT: LazyLock<Regex> =
    LazyLock::new(|| pattern(r#"\bimport\b~(?:type\b~)?[^\s"'/{}*(.,]+~(?:,[^"';]*)?from~["']([^"'\n]*)["']"#));
static DEFAULT_NAMED: LazyLock<Regex> = LazyLock::new(|| pattern(r#"\bdefault\b[^{}]*\}~from~["']([^"'\n]*)["']"#));

/// The modules of the workspace a file loads without naming what it takes from them.
#[derive(Default)]
pub struct Loads {
    /// Loaded as a whole: `* as`, `export *`, `import()`, `require()`.
    pub whole: Vec<String>,
    /// Those whose name goes on after what is written: the start of a template.
    pub begun: Vec<String>,
    /// Whether the file loads modules by a glob.
    pub globs: bool,
    /// Those whose default export the file takes, whatever it calls it.
    pub default: Vec<String>,
}

fn captured<'t>(pattern: &'t Regex, text: &'t str, modules: &'t Modules) -> impl Iterator<Item = String> + 't {
    pattern.captures_iter(text).map(|found| found[1].to_string()).filter(|name| modules.may_be_workspace(name))
}

impl Loads {
    pub fn of(text: &str, modules: &Modules) -> Loads {
        let globs = text.contains("glob") && GLOBBED.is_match(text);
        let named = if text.contains(DEFAULT) { captured(&DEFAULT_NAMED, text, modules).collect() } else { Vec::new() };
        Loads {
            whole: captured(&WHOLE, text, modules).chain(captured(&LOADED, text, modules)).collect(),
            begun: captured(&BEGUN, text, modules).collect(),
            globs,
            default: captured(&DEFAULT_IMPORT, text, modules).chain(named).collect(),
        }
    }
}

/// Whether a file can change what the rest of the program means without anyone importing it.
pub fn declares_for_all(text: &str) -> bool {
    !IS_MODULE.is_match(text) || (text.contains("declare") && DECLARES.is_match(text))
}

fn is_word(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'$') || byte >= 0x80
}

/// The words of a text, also those in its comments and strings.
pub fn words(text: &str) -> impl Iterator<Item = &str> {
    text.as_bytes()
        .split(|byte| !is_word(*byte))
        .filter(|word| !word.is_empty())
        .filter_map(|word| std::str::from_utf8(word).ok())
}

/// Whether the text spells one of the names, or could spell one with an escape.
pub fn mentions(text: &str, names: &HashSet<String>) -> bool {
    let shortest = names.iter().map(String::len).min().unwrap_or(usize::MAX);
    let longest = names.iter().map(String::len).max().unwrap_or(0);
    let escapes_letter = text
        .match_indices("\\u")
        .any(|(at, _)| escaped(&text[at + 2..]).is_some_and(|letter| letter.is_alphanumeric()));
    escapes_letter || words(text).any(|word| (shortest..=longest).contains(&word.len()) && names.contains(word))
}

fn escaped(rest: &str) -> Option<char> {
    let digits = match rest.strip_prefix('{') {
        Some(braced) => braced.split_once('}')?.0,
        None => rest.get(..4)?,
    };
    char::from_u32(u32::from_str_radix(digits, 16).ok()?)
}
