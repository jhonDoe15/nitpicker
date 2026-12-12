//! picomatch's two shortcuts: the plain-pattern branch of `parse` and `parse.fastpaths` of `makeRe`.
use super::Options;
use super::parse::{ONE_CHAR, STAR};

const NO_DOT: &str = "(?!\\.)";
const NO_DOTS: &str = "(?!(?:^|\\/)\\.{1,2}(?:\\/|$))";
const NO_DOTS_SLASH: &str = "(?!\\.{1,2}(?:\\/|$))";

/// JavaScript's `\W` without the `u` flag.
fn is_non_word(char: char) -> bool {
    !(char.is_ascii_alphanumeric() || char == '_')
}

/// The output of `parse` for a pattern without `/ ( ) [ ] { } "` that does not start with `*` or `!`.
pub fn simple(input: &str, opts: Options) -> String {
    let chars: Vec<char> = input.chars().collect();
    let qmark_no_dot = if opts.dot { "[^/]" } else { "[^.\\/]" };
    let (mut out, mut index, mut backslashes) = (String::new(), 0, false);
    while index < chars.len() {
        let escaped = chars[index] == '\\' && chars.get(index + 1).is_some_and(|next| is_non_word(*next));
        let first_at = if escaped { index + 1 } else { index };
        if !escaped && !is_non_word(chars[index]) {
            out.push(chars[index]);
            index += 1;
            continue;
        }
        let first = chars[first_at];
        let mut end = first_at + 1;
        while end < chars.len() && chars[end] == first {
            end += 1;
        }
        let rest = end - first_at - 1;
        let whole: String = chars[index..end].iter().collect();
        let esc = if escaped { "\\" } else { "" };
        let replaced = match first {
            '\\' => {
                backslashes = true;
                whole
            }
            '?' if escaped => format!("{esc}?{}", "[^/]".repeat(rest)),
            '?' if index == 0 => format!("{qmark_no_dot}{}", "[^/]".repeat(rest)),
            '?' => "[^/]".repeat(rest + 1),
            '.' => "\\.".repeat(rest + 1),
            '*' if escaped => format!("{esc}*{}", if rest > 0 { STAR } else { "" }),
            '*' => STAR.to_string(),
            _ if escaped => whole,
            _ => format!("\\{whole}"),
        };
        out.push_str(&replaced);
        index = end;
    }
    if backslashes {
        out = collapse_backslashes(&out);
    }
    format!("^(?:{out})$")
}

fn collapse_backslashes(text: &str) -> String {
    let mut out = String::new();
    let mut run = 0;
    for char in text.chars().chain(std::iter::once('\0')) {
        if char == '\\' {
            run += 1;
            continue;
        }
        if run > 0 {
            out.push_str(if run % 2 == 0 { "\\\\" } else { "\\" });
            run = 0;
        }
        if char != '\0' {
            out.push(char);
        }
    }
    out
}

/// `parse.fastpaths`; `None` when no shortcut fits.
pub fn fastpaths(input: &str, opts: Options) -> Option<String> {
    let input = match input {
        "***" => "*",
        "**/**" | "**/**/**" => "**",
        other => other,
    };
    let input = input.strip_prefix("./").unwrap_or(input);
    create(input, opts).map(|source| format!("{source}\\/?"))
}

fn create(text: &str, opts: Options) -> Option<String> {
    let nodot = if opts.dot { NO_DOTS } else { NO_DOT };
    let slash_dot = if opts.dot { NO_DOTS_SLASH } else { NO_DOT };
    let globstar = super::chars::globstar(opts.dot);
    Some(match text {
        "*" => format!("{nodot}{ONE_CHAR}{STAR}"),
        ".*" => format!("\\.{ONE_CHAR}{STAR}"),
        "*.*" => format!("{nodot}{STAR}\\.{ONE_CHAR}{STAR}"),
        "*/*" => format!("{nodot}{STAR}\\/{ONE_CHAR}{slash_dot}{STAR}"),
        "**" => format!("{nodot}{globstar}"),
        "**/*" => format!("(?:{nodot}{globstar}\\/)?{slash_dot}{ONE_CHAR}{STAR}"),
        "**/*.*" => format!("(?:{nodot}{globstar}\\/)?{slash_dot}{STAR}\\.{ONE_CHAR}{STAR}"),
        "**/.*" => format!("(?:{nodot}{globstar}\\/)?\\.{ONE_CHAR}{STAR}"),
        _ => {
            let (stem, extension) = text.rsplit_once('.')?;
            let lazy_stem_ok = !stem.contains(['\n', '\r', '\u{2028}', '\u{2029}']);
            let word = !extension.is_empty() && extension.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
            if !lazy_stem_ok || !word {
                return None;
            }
            return create(stem, opts).map(|source| format!("{source}\\.{extension}"));
        }
    })
}
