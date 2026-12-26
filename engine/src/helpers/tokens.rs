use super::{Source, names};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::fmt::Write as _;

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

pub fn lex(text: &str, single_quotes: bool) -> Vec<Token<'_>> {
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
    if matches!(
        (body.first(), body.last()),
        (Some(Token::Mark("{")), Some(Token::Mark("}")))
    ) {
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

pub struct Scope<'a> {
    pub source: &'a Source,
    pub fallback: Option<String>,
    pub bound: &'a HashSet<String>,
    pub parameters: &'a [String],
}

fn verbatim(tokens: &[Token], at: usize) -> bool {
    let mark = |index: usize, wanted: &str| matches!(tokens.get(index), Some(Token::Mark(found)) if *found == wanted);
    let path = at > 1 && mark(at - 1, ":") && mark(at - 2, ":");
    let lifetime = at > 0 && mark(at - 1, "'");
    let field = mark(at + 1, ":") && !mark(at + 2, ":");
    path || lifetime || field || mark(at + 1, "!") && !mark(at + 2, "=")
}

pub fn body(scope: &Scope, text: &str) -> Body {
    let Scope {
        source,
        fallback,
        bound,
        parameters,
    } = scope;
    let rust = source.language == "rust";
    let tokens = lex(text, !rust);
    let start = open(&tokens).unwrap_or(0);
    let mut numbers: HashMap<&str, usize> = parameters
        .iter()
        .enumerate()
        .map(|(at, name)| (name.as_str(), at))
        .collect();
    let mut key = String::new();
    let mut origins = BTreeSet::new();
    let inner = trimmed(&tokens[start..]);
    for (at, token) in inner.iter().enumerate() {
        match token {
            Token::Word(name) => {
                let member = at > 0 && inner[at - 1] == Token::Mark(".");
                if member {
                    key.push_str(&names::member(source, name).unwrap_or_else(|| name.to_string()));
                } else if bound.contains(*name) {
                    let next = numbers.len();
                    let number = *numbers.entry(name).or_insert(next);
                    let _ = write!(key, "${number}");
                } else if rust && verbatim(inner, at) {
                    key.push_str(name);
                } else if let Some(origin) = names::origin(source, fallback.as_deref(), name) {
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
