//! The part of shell syntax this port reads exactly as knip's shell parser (unbash) does: simple commands of plain,
//! single-quoted and double-quoted words with leading `NAME=value` assignments and `>`, `>>`, `<` file redirections
//! (which knip ignores), joined by `&&`, `||`, `|` and `;`. Everything else (expansions, escapes, other
//! redirections, groups, compound commands, background jobs, comments, line breaks, reserved words in command
//! position) is refused, so the caller leaves the script to knip.

pub struct Word {
    pub text: String,
    pub value: String,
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
pub fn parse(script: &str) -> Option<Vec<Command>> {
    let tokens = tokens(script)?;
    let mut commands = Vec::new();
    let mut index = 0;
    let mut expect_command = false;
    while index < tokens.len() {
        match &tokens[index] {
            Token::Operator(";") if !expect_command && !commands.is_empty() => {
                index += 1;
                if let Some(Token::Operator(_)) = tokens.get(index) {
                    return None;
                }
            }
            Token::Operator(_) => return None,
            Token::Word(_) | Token::Redirect => {
                let (command, next) = command(&tokens, index)?;
                commands.push(command);
                index = next;
                expect_command = false;
                if let Some(Token::Operator(operator)) = tokens.get(index) {
                    if *operator != ";" {
                        expect_command = true;
                        index += 1;
                    }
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
            command.suffix.push(Word { text: word.text.clone(), value: word.value.clone() });
            continue;
        }
        let name_length = word.text.find(['=', '+']).filter(|&at| is_name(&word.text[..at]));
        match name_length {
            Some(at) if word.text[at..].starts_with('=') => {
                let value = Word { text: word.text[at + 1..].to_string(), value: word.value[at + 1..].to_string() };
                command.prefix.push(Assignment { name: word.text[..at].to_string(), value });
            }
            Some(_) if word.text.contains("+=") => return None,
            _ if RESERVED.contains(&word.text.as_str()) => return None,
            _ => command.name = Some(Word { text: word.text.clone(), value: word.value.clone() }),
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
    if script.contains(['$', '\u{2028}', '\u{2029}', '\u{feff}']) {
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
    let mut index = start;
    while let Some(&c) = chars.get(index) {
        match c {
            ' ' | '\t' | '&' | '|' | ';' => break,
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
                if inner.iter().any(|&c| matches!(c, '$' | '`' | '\\') || c.is_control()) {
                    return None;
                }
                value.extend(inner);
                index = close + 1;
            }
            '$' | '`' | '\\' | '(' | ')' | '{' | '}' | '<' | '>' | '#' | '[' | ']' => return None,
            _ if c.is_control() || c == '\u{feff}' => return None,
            _ => {
                value.push(c);
                index += 1;
            }
        }
    }
    let text: String = chars[start..index].iter().collect();
    Some((Word { text, value }, index))
}
