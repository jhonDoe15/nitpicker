//! The tokens of the shell syntax this port reads exactly as knip's shell parser (unbash) does: words (see `word`),
//! the bare words `[`, `]`, `[[`, `]]`, `{` and `}`, redirections with their target (which knip ignores: file and
//! descriptor redirections with an optional all-digit descriptor, `&>` and here-strings) and the operators `&&`,
//! `||`, `|`, `;`, `(`, `)` and line breaks, with comments and line continuations; and simple commands of those words
//! with leading `NAME=value` assignments. Everything else (arithmetic, process substitutions, `{name}` descriptors,
//! here-documents, background jobs) is refused, so the caller leaves the script to knip.
use super::word;

#[derive(Clone)]
pub struct Word {
    pub text: String,
    pub value: String,
    pub scripts: Vec<String>,
}

pub struct Assignment {
    pub name: String,
    pub value: Word,
}

pub struct Command {
    pub name: Option<Word>,
    pub prefix: Vec<Assignment>,
    pub suffix: Vec<Word>,
}

pub(super) enum Token {
    Word(Word),
    Operator(&'static str),
    /// A whole redirection, its target included.
    Redirect,
}

const RESERVED: [&str; 22] = [
    "if", "then", "else", "elif", "fi", "do", "done", "case", "esac", "while", "until", "for", "in", "function",
    "select", "time", "coproc", "!", "{", "}", "[[", "]]",
];

/// The simple command starting at `tokens[start]` and the index after it; `None` when a reserved word stands where
/// its name would be.
pub(super) fn simple_command(tokens: &[Token], start: usize) -> Option<(Command, usize)> {
    let mut command = Command { name: None, prefix: Vec::new(), suffix: Vec::new() };
    let mut index = start;
    loop {
        let word = match tokens.get(index) {
            Some(Token::Redirect) => {
                index += 1;
                continue;
            }
            Some(Token::Word(word)) => word,
            _ => break,
        };
        index += 1;
        if command.name.is_some() {
            command.suffix.push(word.clone());
            continue;
        }
        let name_length = word.text.find(['=', '+']).filter(|&at| is_name(&word.text[..at]));
        match name_length {
            Some(at) if word.text[at..].starts_with('=') => {
                let (text, value) = (word.text[at + 1..].to_string(), word.value[at + 1..].to_string());
                let value = Word { text, value, scripts: word.scripts.clone() };
                command.prefix.push(Assignment { name: word.text[..at].to_string(), value });
            }
            Some(_) if word.text.contains("+=") => return None,
            _ if RESERVED.contains(&word.text.as_str()) => return None,
            _ => command.name = Some(word.clone()),
        }
    }
    Some((command, index))
}

pub(super) fn is_name(text: &str) -> bool {
    let mut chars = text.chars();
    chars.next().is_some_and(|first| first.is_ascii_alphabetic() || first == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

pub(super) fn tokens(script: &str) -> Option<Vec<Token>> {
    if script.contains(['\u{2028}', '\u{2029}', '\u{feff}']) {
        return None;
    }
    let chars: Vec<char> = script.chars().collect();
    let mut tokens = Vec::new();
    let mut index = 0;
    while index < chars.len() {
        let c = chars[index];
        let next = chars.get(index + 1).copied();
        match c {
            ' ' | '\t' => index += 1,
            '\n' => {
                tokens.push(Token::Operator("\n"));
                index += 1;
            }
            '\\' if next == Some('\n') => index += 2,
            '#' => {
                while chars.get(index).is_some_and(|&c| c != '\n') {
                    index += 1;
                }
            }
            '&' if next == Some('&') => {
                tokens.push(Token::Operator("&&"));
                index += 2;
            }
            '&' if next == Some('>') => {
                let start = index + if chars.get(index + 2) == Some(&'>') { 3 } else { 2 };
                index = redirect_target(&chars, start)?;
                tokens.push(Token::Redirect);
            }
            '|' if next == Some('|') => {
                tokens.push(Token::Operator("||"));
                index += 2;
            }
            '|' if next != Some('&') => {
                tokens.push(Token::Operator("|"));
                index += 1;
            }
            ';' if next != Some(';') && next != Some('&') => {
                tokens.push(Token::Operator(";"));
                index += 1;
            }
            '<' if next == Some('<') && chars.get(index + 2) != Some(&'<') => return None,
            '>' | '<' => {
                let length = match (c, next) {
                    ('<', Some('(')) | ('>', Some('(')) => return None,
                    ('<', Some('<')) => 3,
                    ('<', Some('>' | '&')) | ('>', Some('>' | '&' | '|')) => 2,
                    _ => 1,
                };
                index = redirect_target(&chars, index + length)?;
                tokens.push(Token::Redirect);
            }
            '&' | '|' | ';' => return None,
            '(' if next == Some('(') => return None,
            '(' | ')' => {
                tokens.push(Token::Operator(if c == '(' { "(" } else { ")" }));
                index += 1;
            }
            '{' | '}' if next.is_none_or(|c| matches!(c, ' ' | '\t' | '\n' | '&' | '|' | ';' | ')')) => {
                let text = c.to_string();
                tokens.push(Token::Word(Word { value: text.clone(), text, scripts: Vec::new() }));
                index += 1;
            }
            '[' | ']' => {
                let length = chars[index..].iter().take_while(|&&other| other == c).count();
                let after = chars.get(index + length).copied();
                if length > 2 || after.is_some_and(|c| !matches!(c, ' ' | '\t' | '\n' | '&' | '|' | ';')) {
                    return None;
                }
                let text: String = chars[index..index + length].iter().collect();
                tokens.push(Token::Word(Word { value: text.clone(), text, scripts: Vec::new() }));
                index += length;
            }
            _ => {
                let (word, next) = word::word(&chars, index)?;
                if matches!(chars.get(next), Some('<' | '>')) {
                    if word.text.starts_with('{') {
                        return None;
                    }
                    if word.text.chars().all(|c| c.is_ascii_digit()) {
                        index = next;
                        continue;
                    }
                }
                tokens.push(Token::Word(word));
                index = next;
            }
        }
    }
    Some(tokens)
}

/// The index after the target word of a redirection whose operator ends before `start`; `None` when no word follows
/// on the line.
fn redirect_target(chars: &[char], start: usize) -> Option<usize> {
    let at = blanks_end(chars, start);
    if chars.get(at) == Some(&'#') {
        return None;
    }
    let (_, end) = word::word(chars, at)?;
    (end > at).then_some(end)
}

/// The index after the blanks and line continuations starting at `start`.
fn blanks_end(chars: &[char], start: usize) -> usize {
    let mut at = start;
    loop {
        match chars.get(at) {
            Some(' ' | '\t') => at += 1,
            Some('\\') if chars.get(at + 1) == Some(&'\n') => at += 2,
            _ => return at,
        }
    }
}
