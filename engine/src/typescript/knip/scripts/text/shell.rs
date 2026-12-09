//! The part of shell syntax this port reads exactly as knip's shell parser (unbash) does: simple commands of plain,
//! single-quoted and double-quoted words with leading `NAME=value` assignments and `>`, `>>`, `<` file redirections
//! (which knip ignores), joined by `&&`, `||`, `|`, `;` and line breaks, with comments and line continuations.
//! Parameters, GitHub Actions expressions and simple command substitutions stay as written in a word's value; the
//! substituted scripts are kept with the word, as knip reads them after the commands. Everything else (other
//! expansions, escapes, other redirections, groups, compound commands, background jobs, reserved words in command
//! position) is refused, so the caller leaves the script to knip.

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

enum Token {
    Word(Word),
    Operator(&'static str),
    Redirect,
}

const RESERVED: [&str; 22] = [
    "if", "then", "else", "elif", "fi", "do", "done", "case", "esac", "while", "until", "for", "in", "function",
    "select", "time", "coproc", "!", "{", "}", "[[", "]]",
];

/// The commands of `script` in the order knip walks them, or `None` when the script is outside the supported syntax.
/// Line breaks separate commands like `;` and continue a command after `&&`, `||` and `|`.
pub fn parse(script: &str) -> Option<Vec<Command>> {
    let tokens = tokens(script)?;
    let mut commands = Vec::new();
    let mut index = 0;
    let mut expect_command = false;
    while index < tokens.len() {
        match &tokens[index] {
            Token::Operator("\n") => index += 1,
            Token::Operator(_) => return None,
            Token::Word(_) | Token::Redirect => {
                let (command, next) = command(&tokens, index)?;
                commands.push(command);
                index = next;
                expect_command = false;
                match tokens.get(index) {
                    Some(Token::Operator(";")) => {
                        index += 1;
                        if let Some(Token::Operator(operator)) = tokens.get(index)
                            && *operator != "\n"
                        {
                            return None;
                        }
                    }
                    Some(Token::Operator("\n")) | None => {}
                    Some(Token::Operator(_)) => {
                        expect_command = true;
                        index += 1;
                        while let Some(Token::Operator("\n")) = tokens.get(index) {
                            index += 1;
                        }
                    }
                    Some(_) => return None,
                }
            }
        }
    }
    if expect_command { None } else { Some(commands) }
}

fn command(tokens: &[Token], start: usize) -> Option<(Command, usize)> {
    let mut command = Command { name: None, prefix: Vec::new(), suffix: Vec::new() };
    let mut index = start;
    loop {
        let word = match tokens.get(index) {
            Some(Token::Redirect) => {
                let Some(Token::Word(_)) = tokens.get(index + 1) else { return None };
                index += 2;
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

fn is_name(text: &str) -> bool {
    let mut chars = text.chars();
    chars.next().is_some_and(|first| first.is_ascii_alphabetic() || first == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn tokens(script: &str) -> Option<Vec<Token>> {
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
            '>' | '<' if matches!(next, Some('&' | '|' | '(' | '<' | '>')) && !(c == '>' && next == Some('>')) => {
                return None;
            }
            '>' if next == Some('>') => {
                tokens.push(Token::Redirect);
                index += 2;
            }
            '>' | '<' => {
                tokens.push(Token::Redirect);
                index += 1;
            }
            '&' | '|' | ';' => return None,
            _ => {
                let (word, next) = word(&chars, index)?;
                tokens.push(Token::Word(word));
                index = next;
            }
        }
    }
    Some(tokens)
}

fn word(chars: &[char], start: usize) -> Option<(Word, usize)> {
    let mut value = String::new();
    let mut scripts = Vec::new();
    let mut index = start;
    while let Some(&c) = chars.get(index) {
        match c {
            ' ' | '\t' | '\n' | '&' | '|' | ';' => break,
            '\'' => {
                let close = chars[index + 1..].iter().position(|&c| c == '\'')? + index + 1;
                if chars[index + 1..close].iter().any(|c| c.is_control()) {
                    return None;
                }
                value.extend(&chars[index + 1..close]);
                index = close + 1;
            }
            '"' => {
                let close = chars[index + 1..].iter().position(|&c| c == '"')? + index + 1;
                let inner = &chars[index + 1..close];
                if inner.iter().any(|&c| matches!(c, '`' | '\\') || c.is_control()) {
                    return None;
                }
                let mut at = 0;
                while at < inner.len() {
                    at += if inner[at] == '$' { expansion(inner, at, true, &mut scripts)? } else { 1 };
                }
                value.extend(inner);
                index = close + 1;
            }
            '$' => {
                let length = expansion(chars, index, false, &mut scripts)?;
                value.extend(&chars[index..index + length]);
                index += length;
            }
            '`' | '\\' | '(' | ')' | '{' | '}' | '<' | '>' | '[' | ']' => return None,
            _ if c.is_control() || c == '\u{feff}' => return None,
            _ => {
                value.push(c);
                index += 1;
            }
        }
    }
    let text: String = chars[start..index].iter().collect();
    Some((Word { text, value, scripts }, index))
}

/// The length of the expansion at `chars[start]` (a `$`), whose value is its own text: `$NAME`, `${NAME}`, a special
/// parameter, a GitHub Actions `${{ expression }}` of plain characters, a `$` that expands nothing, or a command
/// substitution `$(…)` without nested parentheses, whose script is added to `scripts`. `None` for every other form
/// (arithmetic and quoting expansions, parameter operators).
fn expansion(chars: &[char], start: usize, quoted: bool, scripts: &mut Vec<String>) -> Option<usize> {
    let rest = &chars[start + 1..];
    let name_length = |from: &[char]| from.iter().take_while(|c| c.is_ascii_alphanumeric() || **c == '_').count();
    match rest.first() {
        None => Some(1),
        Some(c) if c.is_ascii_alphabetic() || *c == '_' => Some(1 + name_length(rest)),
        Some(c) if c.is_ascii_digit() || matches!(c, '@' | '?' | '$' | '#' | '-' | '!' | '*') => Some(2),
        Some(' ' | '\t' | '\n' | ';' | '&' | '|') if !quoted => Some(1),
        Some('"') if quoted => Some(1),
        Some('{') if rest.get(1) == Some(&'{') => {
            let close = rest.windows(2).position(|pair| pair == ['}', '}'])?;
            let inner = &rest[2..close];
            let plain = |c: &char| !matches!(c, '{' | '}' | '"' | '$' | '`' | '\\') && !c.is_control();
            (inner.iter().all(plain) && !inner.contains(&'\'')).then_some(close + 3)
        }
        Some('(') if rest.get(1) != Some(&'(') => {
            let close = substitution_end(&rest[1..], quoted)? + 1;
            scripts.push(rest[1..close].iter().collect());
            Some(close + 2)
        }
        Some('{') => {
            let length = name_length(&rest[1..]);
            let named = length > 0 && !rest[1].is_ascii_digit();
            (named && rest.get(1 + length) == Some(&'}')).then_some(length + 3)
        }
        _ => None,
    }
}

/// Where the `)` closing a command substitution is in `chars` (its text after `$(`): quotes are followed, so a `)`
/// inside them does not close it; parentheses, `#`, escapes, backquotes and line breaks are refused, and so are
/// quotes when the substitution sits inside double quotes.
fn substitution_end(chars: &[char], quoted: bool) -> Option<usize> {
    let mut quote = None;
    for (at, &c) in chars.iter().enumerate() {
        if c.is_control() || matches!(c, '\\' | '`') {
            return None;
        }
        match (quote, c) {
            (Some(open), _) if c == open => quote = None,
            (Some(_), '(' | ')') => return None,
            (Some(_), _) => {}
            (None, '\'' | '"') if quoted => return None,
            (None, '\'' | '"') => quote = Some(c),
            (None, ')') => return Some(at),
            (None, '(' | '#') => return None,
            (None, _) => {}
        }
    }
    None
}
