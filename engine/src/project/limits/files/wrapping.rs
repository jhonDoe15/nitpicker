//! Which long lines could be shorter: not a comment at the start of a file, an import, an address, the text of a
//! string or a directive for a tool.
use crate::project::js_trim;
use crate::project::patterns::{SPACE, js_regex};
use regex::Regex;
use std::sync::LazyLock;

const BLOCK_START: &str = "/*";
const BLOCK_END: &str = "*/";
const IMPORTS: [&str; 6] = [
    r"^import\s[^;]*;?$",
    r#"^export\s+(?:type\s+)?(?:\*|\{[^}]*\})(?:\s+as\s+[\w$]+)?\s+from\s+['"][^'"]*['"];?$"#,
    r#"^\}\s*from\s+['"]"#,
    r"^package\s+[\w.]+;?$",
    r"^from\s+\S+\s+import\s",
    r"^using\s+[\w.]+;?$",
];
const DIRECTIVES: [&str; 14] = [
    "eslint-(?:disable|enable)",
    "oxlint-(?:disable|enable)",
    "prettier-ignore",
    "biome-ignore",
    "@ts-(?:expect-error|ignore|nocheck)",
    "(?:istanbul|c8|v8) ignore",
    r"noqa\b",
    r"type:\s*ignore",
    "pyright:",
    r"nolint\b",
    r"NOSONAR\b",
    "CHECKSTYLE[:.]",
    "@formatter:",
    "spotless:",
];

static IMPORT: LazyLock<Regex> = LazyLock::new(|| js_regex(&IMPORTS.join("|"), false));
static DIRECTIVE: LazyLock<Regex> = LazyLock::new(|| {
    let named = DIRECTIVES.join("|");
    js_regex(&format!(r"(?:^|\s)(?://|/\*|\{{/\*|#)\s*(?:{named})"), false)
});
static ADDRESS: LazyLock<Regex> = LazyLock::new(|| js_regex(r"\b[a-z][\w+.-]*://\S+", true));
static INTERPOLATION: LazyLock<Regex> = LazyLock::new(|| js_regex(r"\$\{[^}]*\}", false));
static SPACED: LazyLock<Regex> = LazyLock::new(|| Regex::new(&format!("^[{SPACE}#]")).expect("a class"));

/// What a line says about the comments at the start of a file.
#[derive(PartialEq)]
enum Header {
    InBlock,
    Outside,
    Code,
}

fn after_block(rest: &str) -> Header {
    match rest.split_once(BLOCK_END) {
        None => Header::InBlock,
        Some((_, after)) if js_trim(after).is_empty() => Header::Outside,
        Some(_) => Header::Code,
    }
}

fn is_line_comment(line: &str) -> bool {
    let marked = |rest: &str| rest.is_empty() || SPACED.is_match(rest);
    line.starts_with("//") || line.strip_prefix('#').is_some_and(marked)
}

/// How many lines at the start of a file are comments or empty.
pub fn leading_comment_lines(lines: &[&str]) -> usize {
    let mut in_block = false;
    let is_header = |line: &&&str| {
        let line = js_trim(line);
        let state = if in_block {
            after_block(line)
        } else if let Some(rest) = line.strip_prefix(BLOCK_START) {
            after_block(rest)
        } else if line.is_empty() || is_line_comment(line) {
            Header::Outside
        } else {
            Header::Code
        };
        in_block = state == Header::InBlock;
        state != Header::Code
    };
    lines.iter().take_while(is_header).count()
}

/// The line without the directive that ends it.
fn without_directive(line: &str) -> &str {
    let Some(directive) = DIRECTIVE.find(line) else {
        return line;
    };
    let (code, comment) = line.split_at(directive.start());
    let after = comment.split_once(BLOCK_END).map_or("", |(_, after)| after);
    if js_trim(after.strip_prefix('}').unwrap_or(after)).is_empty() {
        code.trim_end_matches(crate::project::is_js_space)
    } else {
        line
    }
}

/// The length of the literal at the start of `text`, `None` when it does not end or an escape is cut off by the end of
/// a line.
fn literal(text: &str, quote: char) -> Option<usize> {
    let mut characters = text.char_indices().skip(1);
    while let Some((at, character)) = characters.next() {
        if character == quote {
            return Some(at + 1);
        }
        if character == '\\' {
            characters
                .next()
                .filter(|(_, escaped)| !matches!(escaped, '\n' | '\r' | '\u{2028}' | '\u{2029}'))?;
        }
    }
    None
}

/// The text with each literal in one of the quotes replaced.
fn replaced(text: &str, quotes: &[char], shown: impl Fn(&str) -> String) -> String {
    let mut kept = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(quotes) {
        kept.push_str(&rest[..at]);
        rest = &rest[at..];
        let quote = rest.chars().next().expect("a quote");
        let length = literal(rest, quote);
        match length {
            Some(length) => kept.push_str(&shown(&rest[..length])),
            None => kept.push(quote),
        }
        rest = &rest[length.unwrap_or(1)..];
    }
    kept.push_str(rest);
    kept
}

/// The characters of the line that could go on a line of their own: without the text of strings and addresses.
fn counted_length(line: &str) -> usize {
    let bare = replaced(line, &['`'], |template| {
        let inside: String = INTERPOLATION.find_iter(template).map(|found| found.as_str()).collect();
        format!("`{inside}`")
    });
    let bare = replaced(&bare, &['\'', '"'], |_| "''".to_string());
    ADDRESS.replace_all(&bare, "").chars().count()
}

/// Whether a line over the limit could be under it.
pub fn can_wrap(line: &str, limit: usize) -> bool {
    !IMPORT.is_match(js_trim(line)) && counted_length(without_directive(line)) > limit
}
