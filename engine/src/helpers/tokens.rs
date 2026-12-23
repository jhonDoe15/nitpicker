use super::Source;
use std::collections::{BTreeSet, HashMap, HashSet};

#[derive(Debug, PartialEq)]
pub enum Token<'a> {
    Word(&'a str),
    Quoted(&'a str),
    Mark(&'a str),
}

fn word(letter: char) -> bool {
    letter.is_alphanumeric() || letter == '_' || letter == '$'
}

fn quoted_end(text: &str, quote: char) -> usize {
    let mut escaped = false;
    for (at, letter) in text.char_indices().skip(1) {
        if !escaped && letter == quote {
            return at + letter.len_utf8();
        }
        escaped = !escaped && letter == '\\';
    }
    text.len()
}

pub fn lex<'a>(text: &'a str, single_quotes: bool) -> Vec<Token<'a>> {
    let mut found = Vec::new();
    let mut rest = text;
    while let Some(first) = rest.chars().next() {
        let taken = if rest.starts_with("//") {
            rest.find('\n').unwrap_or(rest.len())
        } else if rest.starts_with("/*") {
            rest.find("*/").map_or(rest.len(), |end| end + 2)
        } else if first.is_whitespace() {
            first.len_utf8()
        } else if word(first) {
            let end = rest.find(|letter| !word(letter)).unwrap_or(rest.len());
            found.push(Token::Word(&rest[..end]));
            end
        } else if first == '"' || first == '`' || (first == '\'' && single_quotes) {
            let end = quoted_end(rest, first);
            found.push(Token::Quoted(&rest[..end]));
            end
        } else {
            found.push(Token::Mark(&rest[..first.len_utf8()]));
            first.len_utf8()
        };
        rest = &rest[taken..];
    }
    found
}

pub struct Body {
    pub key: String,
    pub origins: BTreeSet<String>,
}

fn open(tokens: &[Token]) -> Option<usize> {
    let mut depth = 0i32;
    let mut closed_parameters = false;
    for (at, token) in tokens.iter().enumerate() {
        match token {
            Token::Mark("(") => depth += 1,
            Token::Mark(")") => {
                depth -= 1;
                closed_parameters |= depth == 0;
            }
            Token::Mark("=") if depth == 0 && matches!(tokens.get(at + 1), Some(Token::Mark(">"))) => {
                return Some(at + 2);
            }
            Token::Mark("{") if depth == 0 && closed_parameters => return Some(at),
            _ => {}
        }
    }
    None
}

fn trimmed<'t, 'a>(mut body: &'t [Token<'a>]) -> &'t [Token<'a>] {
    while matches!(body.last(), Some(Token::Mark(";"))) {
        body = &body[..body.len() - 1];
    }
    if matches!((body.first(), body.last()), (Some(Token::Mark("{")), Some(Token::Mark("}")))) {
        body = &body[1..body.len() - 1];
    }
    if matches!(body.first(), Some(Token::Word("return"))) {
        body = &body[1..];
    }
    while matches!(body.last(), Some(Token::Mark(";"))) {
        body = &body[..body.len() - 1];
    }
    body
}

pub fn body(source: &Source, text: &str, bound: &HashSet<String>, parameters: &[String], rust: bool) -> Body {
    let tokens = lex(text, !rust);
    let start = open(&tokens).unwrap_or(0);
    let mut numbers: HashMap<&str, usize> =
        parameters.iter().enumerate().map(|(at, name)| (name.as_str(), at)).collect();
    let mut key = String::new();
    let mut origins = BTreeSet::new();
    let inner = trimmed(&tokens[start..]);
    for (at, token) in inner.iter().enumerate() {
        match token {
            Token::Word(name) => {
                let member = at > 0 && inner[at - 1] == Token::Mark(".");
                if member {
                    key.push_str(name);
                } else if bound.contains(*name) {
                    let next = numbers.len();
                    let number = *numbers.entry(name).or_insert(next);
                    key.push_str(&format!("${number}"));
                } else if let Some(origin) = origin(source, name) {
                    origins.insert(origin.clone());
                    key.push_str(&origin);
                } else {
                    key.push_str(name);
                }
            }
            Token::Quoted(quoted) if quoted.starts_with('\'') && !rust => {
                key.push('"');
                key.push_str(&quoted[1..quoted.len().saturating_sub(1).max(1)]);
                key.push('"');
            }
            Token::Quoted(quoted) => key.push_str(quoted),
            Token::Mark(mark) => key.push_str(mark),
        }
        key.push(' ');
    }
    Body { key, origins }
}

const KEYWORDS: &[&str] = &[
    "return",
    "new",
    "if",
    "else",
    "for",
    "while",
    "const",
    "let",
    "var",
    "typeof",
    "instanceof",
    "in",
    "of",
    "this",
    "true",
    "false",
    "null",
    "undefined",
    "await",
    "yield",
    "as",
    "is",
    "final",
    "mut",
    "self",
    "match",
    "super",
    "int",
    "long",
    "double",
    "float",
    "boolean",
    "char",
    "byte",
    "short",
    "void",
    "switch",
    "case",
    "throw",
    "try",
    "catch",
    "break",
    "continue",
    "move",
    "ref",
    "Self",
    "do",
    "default",
    "finally",
    "delete",
];

fn origin(source: &Source, name: &str) -> Option<String> {
    if KEYWORDS.contains(&name) || name.starts_with(|letter: char| letter.is_ascii_digit()) {
        return None;
    }
    if let Some(found) = source.origins.get(name) {
        return Some(found.clone());
    }
    source.fallback.as_ref().map(|space| format!("{space}?{name}"))
}
