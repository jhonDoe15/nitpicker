//! The Java token stream the reuse definitions read: a port of the Java half of
//! `languages/java/adapters/reuse/source/tokens/jvm-tokens.mts` and `jvm-literals.mts`. The TypeScript scanner stays
//! the fallback (engine off, Kotlin, base snapshots), so both must cut the same tokens: the classes below spell out
//! what JavaScript's `\s`, `\w`, `\d` and `.` match, since Rust's regex reads them as Unicode classes.
use regex::Regex;
use serde::Serialize;
use std::sync::OnceLock;

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Token {
    pub text: String,
    pub kind: &'static str,
    pub line: usize,
}

/// JavaScript's `\s`: the Zs space separators, the ASCII controls, the line terminators and the byte order mark.
const JS_SPACE: &str =
    r"\t\n\x0B\x0C\r \u{A0}\u{1680}\u{2000}-\u{200A}\u{2028}\u{2029}\u{202F}\u{205F}\u{3000}\u{FEFF}";

fn patterns() -> &'static [(&'static str, Regex); 4] {
    static PATTERNS: OnceLock<[(&'static str, Regex); 4]> = OnceLock::new();
    PATTERNS.get_or_init(|| {
        let compile = |pattern: &str| Regex::new(&format!("^(?:{pattern})")).expect("pattern");
        [
            ("identifier", compile(r"[\p{L}_$][\p{L}\p{N}_$]*|`[^`\n]+`")),
            (
                "number",
                compile(
                    r"(?:0[xXbB][0-9A-Za-z_]|[0-9][0-9_]*(?:\.[0-9][0-9_]*)?(?:[eE][+-]?[0-9])?|\.[0-9][0-9_]*(?:[eE][+-]?[0-9])?)[0-9A-Za-z_]*",
                ),
            ),
            ("char", compile(r"'(?:\\(?:u[0-9a-fA-F]{4}|[^\n\r\u{2028}\u{2029}])|[^'\\\n])*'")),
            (
                "operator",
                compile(&format!(
                    r"(?:>>>=|<<=|>>=|\.\.\.|===|!==|\.\.<|\?\.|\?:|::|->|==|!=|<=|>=|&&|\|\||\+\+|--|[+\-*/%&|^]=|!!|\.\.|<<|[^{JS_SPACE}0-9A-Za-z_])"
                )),
            ),
        ]
    })
}

fn is_js_space(character: char) -> bool {
    matches!(
        character,
        '\t' | '\n' | '\u{0B}' | '\u{0C}' | '\r' | ' ' | '\u{A0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200A}' | '\u{2028}' | '\u{2029}' | '\u{202F}' | '\u{205F}' | '\u{3000}' | '\u{FEFF}'
    )
}

fn next_non_space(source: &str, at: usize) -> Option<usize> {
    source
        .get(at..)?
        .char_indices()
        .find(|(_, character)| !is_js_space(*character))
        .map(|(offset, _)| at + offset)
}

/// The end of a `/* */` comment: Java comments do not nest.
fn block_comment_end(source: &str, index: usize) -> usize {
    source[index + 2..]
        .find("*/")
        .map_or(source.len(), |offset| index + 2 + offset + 2)
}

/// The end of a string literal or text block that starts at `index`. A plain string ends at its closing quote, or
/// before the line break when it is left open; an escape takes the next character whatever it is.
fn string_end(source: &str, index: usize) -> usize {
    let bytes = source.as_bytes();
    let raw = source[index..].starts_with("\"\"\"");
    let mut at = index + if raw { 3 } else { 1 };
    while at < bytes.len() {
        match bytes[at] {
            b'\\' => at += 1 + source[at + 1..].chars().next().map_or(1, char::len_utf8),
            b'"' if !raw => return at + 1,
            b'\n' if !raw => return at,
            b'"' if source[at..].starts_with("\"\"\"") => {
                let after = at + 3;
                return after + bytes[after..].iter().take_while(|byte| **byte == b'"').count();
            }
            _ => at += 1,
        }
    }
    source.len()
}

fn next_token(source: &str, index: usize) -> (&'static str, usize) {
    let rest = &source[index..];
    if rest.starts_with("//") {
        return ("comment", rest.find('\n').map_or(source.len(), |offset| index + offset));
    }
    if rest.starts_with("/*") {
        return ("comment", block_comment_end(source, index));
    }
    if rest.starts_with('"') {
        return ("string", string_end(source, index));
    }
    for (kind, pattern) in patterns() {
        if let Some(found) = pattern.find(rest) {
            return (*kind, index + found.end());
        }
    }
    ("operator", index + rest.chars().next().map_or(1, char::len_utf8))
}

/// The tokens of Java source text, comments left out, each with its 1-based line.
pub fn tokenize(source: &str) -> Vec<Token> {
    let mut tokens = Vec::new();
    let (mut at, mut line, mut counted) = (0, 1, 0);
    while let Some(index) = next_non_space(source, at) {
        let (kind, end) = next_token(source, index);
        if kind != "comment" {
            line += source.as_bytes()[counted..index]
                .iter()
                .filter(|byte| **byte == b'\n')
                .count();
            counted = index;
            tokens.push(Token {
                text: source[index..end].to_string(),
                kind,
                line,
            });
        }
        at = end;
    }
    tokens
}
