//! nitpicker's own glob dialect, as `shared/paths/glob.mts` reads it: `**/`, `**`, `*`, `?`, a backslash before a
//! literal character and nested `{a,b}`. Every other character stands for itself, `[` too.
use regex::{Regex, RegexBuilder};
use std::borrow::Cow;

/// What `.` takes in a JavaScript regular expression without flags.
pub const ANY: &str = r"[^\n\r\u{2028}\u{2029}]";
const SURROGATES: u32 = 0xD800;
const STAND_INS: u32 = 0x10_F000;
const PROGRAM_BYTES: usize = 256 << 20;

enum Token {
    Literal(char),
    Directories,
    Anything,
    Segment,
    One,
    Open,
    Or,
    Close,
}

fn tokens(glob: &str) -> (Vec<Token>, bool) {
    let mut found = Vec::new();
    let mut depth = 0;
    let mut rest = glob.chars();
    while let Some(character) = rest.next() {
        found.push(match character {
            '{' => {
                depth += 1;
                Token::Open
            }
            '}' if depth > 0 => {
                depth -= 1;
                Token::Close
            }
            ',' if depth > 0 => Token::Or,
            '\\' => Token::Literal(rest.next().unwrap_or('\\')),
            '*' if rest.as_str().starts_with("*/") => {
                rest.nth(1);
                Token::Directories
            }
            '*' if rest.as_str().starts_with('*') => {
                rest.next();
                Token::Anything
            }
            '*' => Token::Segment,
            '?' => Token::One,
            other => Token::Literal(other),
        });
    }
    (found, depth == 0)
}

/// The source of a JavaScript regular expression that takes the characters of `text` literally.
pub fn escape_js(text: &str) -> String {
    text.chars().fold(String::new(), |mut escaped, character| {
        if r"$()*+.?[\]^{|}".contains(character) {
            escaped.push('\\');
        }
        escaped.push(character);
        escaped
    })
}

/// The glob as the source of a JavaScript regular expression.
pub fn js_source(glob: &str) -> String {
    let body: String = tokens(glob)
        .0
        .iter()
        .map(|token| match token {
            Token::Literal(character) => escape_js(character.encode_utf8(&mut [0; 4])),
            Token::Directories => "(?:|.*/)".to_string(),
            Token::Anything => ".*".to_string(),
            Token::Segment => "[^/]*".to_string(),
            Token::One => "[^/]".to_string(),
            Token::Open => "(?:".to_string(),
            Token::Or => "|".to_string(),
            Token::Close => ")".to_string(),
        })
        .collect();
    format!("^(?:{body})$")
}

/// The text with each character outside the Basic Multilingual Plane as two stand-ins, one per UTF-16 code unit: `?`
/// takes one code unit in JavaScript.
fn code_units(text: &str) -> Cow<'_, str> {
    if text.chars().all(|character| character.len_utf16() == 1) {
        return Cow::Borrowed(text);
    }
    let stand_in = |unit: u16| char::from_u32(STAND_INS + u32::from(unit) - SURROGATES).expect("a private character");
    let mut units = String::new();
    for character in text.chars() {
        if character.len_utf16() == 1 {
            units.push(character);
        } else {
            units.extend(character.encode_utf16(&mut [0; 2]).iter().map(|unit| stand_in(*unit)));
        }
    }
    Cow::Owned(units)
}

fn own_source(glob: &str) -> Result<String, String> {
    let (tokens, closed) = tokens(glob);
    if !closed {
        let shown = serde_json::to_string(glob).expect("json");
        return Err(format!("Invalid glob {shown}: a \"{{\" is never closed"));
    }
    Ok(tokens
        .iter()
        .map(|token| match token {
            Token::Literal(character) => regex::escape(&code_units(character.encode_utf8(&mut [0; 4]))),
            Token::Directories => format!("(?:|{ANY}*/)"),
            Token::Anything => format!("{ANY}*"),
            Token::Segment => "[^/]*".to_string(),
            Token::One => "[^/]".to_string(),
            Token::Open => "(?:".to_string(),
            Token::Or => "|".to_string(),
            Token::Close => ")".to_string(),
        })
        .collect())
}

/// Globs that are asked together: a path matches when one of them takes it.
#[derive(Debug)]
pub struct Globs(Option<Regex>);

impl Globs {
    pub fn new<Glob: AsRef<str>>(globs: &[Glob]) -> Result<Globs, String> {
        if globs.is_empty() {
            return Ok(Globs(None));
        }
        let sources: Vec<String> = globs
            .iter()
            .map(|glob| own_source(glob.as_ref()))
            .collect::<Result<_, _>>()?;
        RegexBuilder::new(&format!("^(?:(?:{}))$", sources.join(")|(?:")))
            .size_limit(PROGRAM_BYTES)
            .build()
            .map(|regex| Globs(Some(regex)))
            .map_err(|problem| format!("globs that cannot be read: {problem}"))
    }

    pub fn is_match(&self, path: &str) -> bool {
        self.0.as_ref().is_some_and(|regex| regex.is_match(&code_units(path)))
    }
}

#[cfg(test)]
mod tests;
