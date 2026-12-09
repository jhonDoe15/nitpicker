//! One word of the shell subset, read as unbash reads it: plain characters, `\` escapes, single and double quotes,
//! and the expansions `$NAME`, `${…}` (parameter operators included), specials, GitHub Actions `${{ … }}` and command
//! substitutions `$(…)` and `` `…` ``. An expansion's value is its own text; a substitution's script is kept with the
//! word, as knip reads it after the commands. Anything else is refused, so the caller leaves the script to knip.
use super::shell::Word;

/// Far below unbash's nesting limit (256) for `${` inside `${`.
const MAX_PARAMETER_DEPTH: usize = 16;

/// The word starting at `chars[start]` and the index after it; it ends before a blank, `&`, `|`, `;`, `)`, `<` or
/// `>`. A line continuation inside it is refused: unbash still reads the word as a reserved word when the rest spells
/// one. Quotes may hold line breaks and tabs.
pub(super) fn word(chars: &[char], start: usize) -> Option<(Word, usize)> {
    let mut value = String::new();
    let mut scripts = Vec::new();
    let mut index = start;
    while let Some(&c) = chars.get(index) {
        match c {
            ' ' | '\t' | '\n' | '&' | '|' | ';' | ')' | '<' | '>' => break,
            '\\' => match chars.get(index + 1) {
                None => {
                    value.push('\\');
                    index += 1;
                }
                Some(&escaped) if plain(escaped) => {
                    value.push(escaped);
                    index += 2;
                }
                Some(_) => return None,
            },
            '\'' => {
                let close = chars[index + 1..].iter().position(|&c| c == '\'')? + index + 1;
                if !chars[index + 1..close].iter().copied().all(quoted_plain) {
                    return None;
                }
                value.extend(&chars[index + 1..close]);
                index = close + 1;
            }
            '"' => index = double_quoted(chars, index + 1, &mut value, &mut scripts)?,
            '$' => {
                let length = expansion(chars, index, false, &mut scripts)?;
                value.extend(&chars[index..index + length]);
                index += length;
            }
            '{' => {
                let end = brace_end(chars, index)?;
                value.extend(&chars[index..end]);
                index = end;
            }
            '`' => index = backquoted(chars, index, false, &mut value, &mut scripts)?,
            '(' | '[' | ']' => return None,
            _ if !plain(c) => return None,
            _ => {
                value.push(c);
                index += 1;
            }
        }
    }
    let text: String = chars[start..index].iter().collect();
    Some((Word { text, value, scripts }, index))
}

/// The index after a `{` in a word: after the whole brace expansion (kept as written) when unbash reads one there,
/// else after the `{` alone. `None` when the expansion holds anything but plain characters, `$NAME` and braces.
fn brace_end(chars: &[char], start: usize) -> Option<usize> {
    if chars.get(start + 1).is_none_or(|c| *c <= ' ' || *c == '}') {
        return Some(start + 1);
    }
    let mut depth = 1;
    let mut separated = false;
    let mut at = start + 1;
    while let Some(&c) = chars.get(at) {
        match c {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(if separated { at + 1 } else { start + 1 });
                }
            }
            _ if c <= ' ' || matches!(c, ';' | '|' | '&') => return Some(start + 1),
            '\\' | '\'' | '"' | '`' | '(' | ')' | '<' | '>' => return None,
            ',' if depth == 1 => separated = true,
            '.' if depth == 1 && chars.get(at + 1) == Some(&'.') => separated = true,
            _ if !plain(c) => return None,
            _ => {}
        }
        at += 1;
    }
    Some(start + 1)
}

pub(super) fn plain(c: char) -> bool {
    !c.is_control() && c != '\u{feff}'
}

/// A character kept as written inside quotes: a plain one, a line break or a tab.
fn quoted_plain(c: char) -> bool {
    plain(c) || c == '\n' || c == '\t'
}

/// The double-quoted text starting at `chars[start]` (after its `"`): `\` keeps its meaning only before `$`, `` ` ``,
/// `"`, `\` and a line break; expansions keep their text. Answers the index after the closing `"`.
fn double_quoted(chars: &[char], start: usize, value: &mut String, scripts: &mut Vec<String>) -> Option<usize> {
    let mut index = start;
    loop {
        let c = *chars.get(index)?;
        match c {
            '"' => return Some(index + 1),
            '\\' => {
                let next = *chars.get(index + 1)?;
                match next {
                    '\n' => {}
                    '$' | '`' | '"' | '\\' => value.push(next),
                    _ if plain(next) => value.extend(['\\', next]),
                    _ => return None,
                }
                index += 2;
            }
            '$' => {
                let length = expansion(chars, index, true, scripts)?;
                value.extend(&chars[index..index + length]);
                index += length;
            }
            '`' => index = backquoted(chars, index, true, value, scripts)?,
            _ if !quoted_plain(c) => return None,
            _ => {
                value.push(c);
                index += 1;
            }
        }
    }
}

/// The backquoted substitution at `chars[start]`, kept as written in `value`, and the index after it. Its script, added
/// to `scripts`, drops a `\` before `$`, `` ` ``, `\` (and `"` when `quoted`) and keeps it before anything else.
fn backquoted(chars: &[char], start: usize, quoted: bool, value: &mut String, out: &mut Vec<String>) -> Option<usize> {
    let mut script = String::new();
    let mut at = start + 1;
    while chars.get(at)? != &'`' {
        if chars[at] == '\\' {
            let next = *chars.get(at + 1)?;
            if !matches!(next, '$' | '`' | '\\') && !(quoted && next == '"') {
                script.push('\\');
            }
            at += 1;
        }
        script.push(chars[at]);
        at += 1;
    }
    value.extend(&chars[start..=at]);
    out.push(script);
    Some(at + 1)
}

/// The length of the expansion at `chars[start]` (a `$`), whose value is its own text: `$NAME`, a special parameter,
/// a GitHub Actions `${{ expression }}` of plain characters, a parameter expansion `${…}`, a `$` that expands nothing,
/// or a command substitution `$(…)` without the word `case`, whose script is added to `scripts`. `None` for every other
/// form (arithmetic, ANSI-C and locale quoting, `${ …; }` and `${| …; }` substitutions).
fn expansion(chars: &[char], start: usize, quoted: bool, scripts: &mut Vec<String>) -> Option<usize> {
    let rest = &chars[start + 1..];
    match rest.first() {
        None => Some(1),
        Some(c) if c.is_ascii_alphabetic() || *c == '_' => {
            Some(1 + rest.iter().take_while(|c| c.is_ascii_alphanumeric() || **c == '_').count())
        }
        Some(c) if c.is_ascii_digit() || matches!(c, '@' | '?' | '$' | '#' | '-' | '!' | '*') => Some(2),
        Some(' ' | '\t' | '\n' | ';' | '&' | '|' | ')') if !quoted => Some(1),
        Some('"' | '\'') if quoted => Some(1),
        Some('{') if rest.get(1) == Some(&'{') => github_end(&rest[2..]).map(|close| close + 5),
        Some('{') if !matches!(rest.get(1), Some(' ' | '\t' | '\n' | '|' | '}') | None) => {
            parameter_end(&rest[1..]).map(|close| close + 3)
        }
        Some('(') if rest.get(1) != Some(&'(') => {
            let close = substitution_end(&rest[1..])? + 1;
            let script: String = rest[1..close].iter().collect();
            (!script.contains("case")).then(|| scripts.push(script))?;
            Some(close + 2)
        }
        _ => None,
    }
}

/// Where the `}}` closing a GitHub Actions expression is in `chars` (its text after `${{`): quotes of plain characters
/// are followed; braces, `$`, escapes and backquotes are refused.
fn github_end(chars: &[char]) -> Option<usize> {
    let mut at = 0;
    while let Some(&c) = chars.get(at) {
        match c {
            '}' => return (chars.get(at + 1) == Some(&'}')).then_some(at),
            '\'' | '"' => at += simple_quote_end(&chars[at + 1..], c)? + 1,
            '{' | '$' | '`' | '\\' => return None,
            _ if !plain(c) => return None,
            _ => {}
        }
        at += 1;
    }
    None
}

/// Where the `quote` closing a quoted text of plain characters without `$`, backquotes, escapes or braces is in
/// `chars` (its text after the opening quote).
fn simple_quote_end(chars: &[char], quote: char) -> Option<usize> {
    let close = chars.iter().position(|&c| c == quote)?;
    let simple = |c: &char| !matches!(c, '$' | '`' | '\\' | '{' | '}') && plain(*c);
    chars[..close].iter().all(simple).then_some(close)
}

/// Where the `}` closing a parameter expansion is in `chars` (its text after `${`): nested `${…}`, `$NAME`, `$$` and
/// quotes of plain characters and `\` pairs are followed; substitutions, backquotes, other braces and `$` forms, and
/// line breaks are refused.
fn parameter_end(chars: &[char]) -> Option<usize> {
    let mut depth = 1;
    let mut at = 0;
    while let Some(&c) = chars.get(at) {
        match c {
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(at);
                }
            }
            '$' => match chars.get(at + 1) {
                Some('{') if depth < MAX_PARAMETER_DEPTH && chars.get(at + 2).is_some_and(|c| name_start(*c)) => {
                    depth += 1;
                    at += 1;
                }
                Some('$') => at += 1,
                Some(c) if name_start(*c) => {}
                _ => return None,
            },
            '\'' | '"' => at += simple_quote_end(&chars[at + 1..], c)? + 1,
            '\\' => {
                chars.get(at + 1).copied().filter(|c| plain(*c))?;
                at += 1;
            }
            '{' | '`' => return None,
            _ if !plain(c) => return None,
            _ => {}
        }
        at += 1;
    }
    None
}

fn name_start(c: char) -> bool {
    c.is_ascii_alphabetic() || c == '_'
}

/// Where the `)` closing a command substitution is in `chars` (its text after `$(`): quotes and `\` pairs are
/// followed, so a `)` inside them does not close it; parentheses outside quotes, `#`, `$(`, `$\`, backquotes and line
/// breaks outside quotes are refused.
fn substitution_end(chars: &[char]) -> Option<usize> {
    let mut at = 0;
    while let Some(&c) = chars.get(at) {
        match c {
            ')' => return Some(at),
            '(' | '#' | '`' => return None,
            '\\' => {
                chars.get(at + 1).copied().filter(|c| plain(*c))?;
                at += 1;
            }
            '$' if matches!(chars.get(at + 1), Some('(' | '\\')) => return None,
            '\'' => {
                let close = chars[at + 1..].iter().position(|&c| c == '\'')?;
                if !chars[at + 1..at + 1 + close].iter().copied().all(quoted_plain) {
                    return None;
                }
                at += close + 1;
            }
            '"' => at += quoted_end(&chars[at + 1..])? + 1,
            _ if !plain(c) => return None,
            _ => {}
        }
        at += 1;
    }
    None
}

/// Where the closing `"` is in `chars` inside a command substitution: `\` pairs are skipped; `$(`, `${` and backquotes
/// are refused.
fn quoted_end(chars: &[char]) -> Option<usize> {
    let mut at = 0;
    while let Some(&c) = chars.get(at) {
        match c {
            '"' => return Some(at),
            '\\' => {
                chars.get(at + 1).copied().filter(|c| plain(*c))?;
                at += 1;
            }
            '$' if matches!(chars.get(at + 1), Some('(' | '{')) => return None,
            '`' => return None,
            _ if !quoted_plain(c) => return None,
            _ => {}
        }
        at += 1;
    }
    None
}
