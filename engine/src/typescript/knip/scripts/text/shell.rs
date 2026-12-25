//! The tokens of the shell syntax this port reads exactly as knip's shell parser (unbash) does: words (see `word`),
//! the bare words `{` and `}`, redirections with their target (which knip ignores: file and descriptor redirections
//! with an optional all-digit descriptor, `&>`, here-strings and here-documents, whose body lines are skipped at the
//! next line break), arithmetic commands `(( … ))`, C-style `for` headers, the regular expression after `=~`, and the
//! operators `&&`, `||`, `|`, `;`, `;;`, `;&`, `;;&`, `(`, `)`, `&` and line breaks, with comments and line
//! continuations; and simple commands of those words with leading assignments (`name=`, `name+=`, `name[index]=`,
//! arrays). Everything else (process substitutions, `{name}` descriptors, `|&`) is refused, so the caller leaves the
//! script to knip.
use super::word;

#[derive(Clone)]
pub struct Word {
    pub text: String,
    pub value: String,
    pub scripts: Vec<String>,
    /// Where the `=` is when unbash reads the word as an assignment in front of a command.
    pub assign: Option<usize>,
}

pub struct Assignment {
    pub name: String,
    /// `None` for an array assignment `name=( … )`, whose elements knip does not read.
    pub value: Option<Word>,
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
    /// An arithmetic command `(( … ))`.
    Arithmetic,
    /// The `(( …; …; … ))` header of a C-style `for`.
    ForHeader,
    /// The regular expression after `=~` in a test.
    Regex,
}

pub(super) const RESERVED: [&str; 22] = [
    "if", "then", "else", "elif", "fi", "do", "done", "case", "esac", "while", "until", "for", "in", "function",
    "select", "time", "coproc", "!", "{", "}", "[[", "]]",
];

/// The simple command starting at `tokens[start]` and the index after it; `None` when a reserved word stands where
/// its name would be.
pub(super) fn simple_command(tokens: &[Token], start: usize) -> Option<(Command, usize)> {
    let mut command = Command {
        name: None,
        prefix: Vec::new(),
        suffix: Vec::new(),
    };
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
        match word.assign {
            Some(at) => command.prefix.push(word::assignment(&word.text, at)?),
            None if RESERVED.contains(&word.text.as_str()) => return None,
            None => command.name = Some(word.clone()),
        }
    }
    Some((command, index))
}

pub(super) fn is_name(text: &str) -> bool {
    let mut chars = text.chars();
    chars
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic() || first == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

pub(super) fn tokens(script: &str) -> Option<Vec<Token>> {
    if script.contains(['\u{2028}', '\u{2029}', '\u{feff}']) {
        return None;
    }
    let chars: Vec<char> = script.chars().collect();
    let mut tokens = Vec::new();
    let mut here_documents: Vec<(String, bool)> = Vec::new();
    let mut index = 0;
    while index < chars.len() {
        let c = chars[index];
        let next = chars.get(index + 1).copied();
        if after_regex_operator(&tokens) && c != ' ' && c != '\t' {
            let end = word::span::regex_end(&chars, index)?;
            (end > index).then_some(())?;
            tokens.push(Token::Regex);
            index = end;
            continue;
        }
        match c {
            ' ' | '\t' => index += 1,
            '\n' => {
                tokens.push(Token::Operator("\n"));
                index += 1;
                for (delimiter, strip) in here_documents.drain(..) {
                    index = here_document_end(&chars, index, &delimiter, strip);
                }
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
            ';' => {
                let (operator, length) = match (next, chars.get(index + 2)) {
                    (Some(';'), Some('&')) => (";;&", 3),
                    (Some(';'), _) => (";;", 2),
                    (Some('&'), _) => (";&", 2),
                    _ => (";", 1),
                };
                tokens.push(Token::Operator(operator));
                index += length;
            }
            '<' if next == Some('<') && chars.get(index + 2) != Some(&'<') => {
                let strip = chars.get(index + 2) == Some(&'-');
                let (delimiter, end) = here_delimiter(&chars, index + if strip { 3 } else { 2 })?;
                here_documents.push((delimiter, strip));
                tokens.push(Token::Redirect);
                index = end;
            }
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
            '&' => {
                tokens.push(Token::Operator("&"));
                index += 1;
            }
            '|' => return None,
            '(' if after_for(&tokens) => {
                index = word::span::for_header_end(&chars, index + 1)?;
                tokens.push(Token::ForHeader);
            }
            '(' if next == Some('(') => {
                index = word::span::arithmetic_end(&chars, index)?;
                tokens.push(Token::Arithmetic);
            }
            '(' | ')' => {
                tokens.push(Token::Operator(if c == '(' { "(" } else { ")" }));
                index += 1;
            }
            '{' | '}' if next.is_none_or(|c| matches!(c, ' ' | '\t' | '\n' | '&' | '|' | ';' | ')')) => {
                let text = c.to_string();
                tokens.push(Token::Word(Word {
                    value: text.clone(),
                    text,
                    scripts: Vec::new(),
                    assign: None,
                }));
                index += 1;
            }
            _ => {
                let (word, next) = word::word(&chars, index)?;
                if !here_documents.is_empty() && word.text.contains('\n') {
                    return None;
                }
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

fn after_for(tokens: &[Token]) -> bool {
    matches!(tokens.last(), Some(Token::Word(word)) if word.text == "for")
}

/// Whether the next word is the regular expression of a `=~` test: unbash reads it so only after the operator, and
/// the grammar refuses the token anywhere else.
fn after_regex_operator(tokens: &[Token]) -> bool {
    matches!(tokens.last(), Some(Token::Word(word)) if word.text == "=~")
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

/// The delimiter of a here-document whose `<<` or `<<-` ends before `start` and the index after it: plain characters,
/// `\` escapes and quotes of plain characters (no `$`, backquotes or escapes inside double quotes); `None` for any
/// other form, and when no delimiter follows.
fn here_delimiter(chars: &[char], start: usize) -> Option<(String, usize)> {
    let mut at = blanks_end(chars, start);
    if chars.get(at) == Some(&'#') {
        return None;
    }
    let mut delimiter = String::new();
    let mut quoted = false;
    while let Some(&c) = chars.get(at) {
        match c {
            ' ' | '\t' | '\n' | '|' | '&' | ';' | '(' | ')' | '<' | '>' => break,
            '\'' | '"' => {
                let close = chars[at + 1..].iter().position(|&other| other == c)? + at + 1;
                let inner = &chars[at + 1..close];
                if !inner
                    .iter()
                    .all(|&c| word::plain(c) && (c == '\'' || !matches!(c, '\\' | '$' | '`')))
                {
                    return None;
                }
                delimiter.extend(inner);
                quoted = true;
                at = close + 1;
            }
            '\\' => {
                let escaped = chars.get(at + 1).copied().filter(|&c| word::plain(c))?;
                delimiter.push(escaped);
                quoted = true;
                at += 2;
            }
            '$' | '`' => return None,
            _ if !word::plain(c) => return None,
            _ => {
                delimiter.push(c);
                at += 1;
            }
        }
    }
    (quoted || !delimiter.is_empty()).then_some((delimiter, at))
}

/// The index after the body of a here-document starting at `start`: after the first line that is `delimiter` (once
/// leading tabs are dropped when `strip`), else the end of the script.
fn here_document_end(chars: &[char], start: usize, delimiter: &str, strip: bool) -> usize {
    let delimiter: Vec<char> = delimiter.chars().collect();
    let mut at = start;
    while at < chars.len() {
        let end = chars[at..]
            .iter()
            .position(|&c| c == '\n')
            .map_or(chars.len(), |offset| at + offset);
        let mut line = at;
        if strip {
            line += chars[at..end].iter().take_while(|&&c| c == '\t').count();
        }
        at = (end + 1).min(chars.len());
        if chars[line..end] == delimiter[..] {
            break;
        }
    }
    at
}
