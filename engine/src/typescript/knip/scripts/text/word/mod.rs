//! One word of the shell subset, read as unbash reads it: plain characters (brackets included), `\` escapes, single,
//! double, ANSI-C (`$'…'`) and locale (`$"…"`) quotes, arrays and extended globs `=(…)` `@(…)` (kept as written), and
//! the expansions `$NAME`, `${…}` (parameter operators included), specials, GitHub Actions `${{ … }}`, arithmetic
//! `$((…))` and command substitutions `$(…)` and `` `…` ``. An expansion's value is its own text; a substitution's
//! script is kept with the word, as knip reads it after the commands. Anything else is refused, so the caller leaves
//! the script to knip.
use super::shell::Word;
use assign::Scan;
use span::{brace_end, group_end};
use substitution::substitution_end;

mod assign;
pub(super) use assign::assignment;
pub(super) mod span;

mod ansi_c;
mod substitution;

/// Far below unbash's nesting limit (256) for `${` inside `${`.
const MAX_PARAMETER_DEPTH: usize = 16;

/// The word starting at `chars[start]` and the index after it; it ends before a blank, `&`, `|`, `;`, `)`, `<` or
/// `>`, and before `(` after plain name characters (a function definition). A line continuation inside it is
/// refused: unbash still reads the word as a reserved word when the rest spells one. Quotes may hold line breaks and
/// tabs.
pub(super) fn word(chars: &[char], start: usize) -> Option<(Word, usize)> {
    let mut value = String::new();
    let mut scripts = Vec::new();
    let mut scan = Scan::new();
    let mut last: Option<(char, bool)> = None;
    let mut index = start;
    while let Some(&c) = chars.get(index) {
        let before = index;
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
            '$' if chars.get(index + 1) == Some(&'\'') => {
                let (decoded, end) = ansi_c::quoted(chars, index + 2)?;
                value.push_str(&decoded);
                index = end;
            }
            '$' if chars.get(index + 1) == Some(&'"') => {
                index = double_quoted(chars, index + 2, &mut value, &mut scripts)?;
            }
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
            '(' if last.is_some_and(|(last, _)| matches!(last, '?' | '@' | '*' | '+' | '!' | '=')) => {
                let (prefix, written) = last?;
                if !written {
                    return None;
                }
                let close = group_end(chars, index + 1, prefix == '=')?;
                if chars[index..close].contains(&'\\') {
                    return None;
                }
                value.extend(&chars[index..=close]);
                index = close + 1;
                last = Some((')', true));
                continue;
            }
            '(' if index > start && chars[start..index].iter().all(|&c| function_name_char(c)) => break,
            '(' => return None,
            _ if !plain(c) => return None,
            _ => {
                value.push(c);
                scan.plain(c, index - start);
                index += 1;
                last = Some((c, true));
                continue;
            }
        }
        scan.special();
        last = last_value(chars, before, index).or(last);
    }
    if scan.in_index() && index < chars.len() {
        return None;
    }
    let text: String = chars[start..index].iter().collect();
    Some((
        Word {
            text,
            value,
            scripts,
            assign: scan.operator(),
        },
        index,
    ))
}

/// The last character of the value unbash notes after the quote, escape or expansion at `chars[start..end]`, which
/// may start an extended glob before `(`: the escaped character, the last one inside quotes (none when they are
/// empty), else the last one written.
fn last_value(chars: &[char], start: usize, end: usize) -> Option<(char, bool)> {
    let last = match chars[start] {
        '\\' => chars.get(start + 1).copied().unwrap_or('\\'),
        '\'' | '"' if end - start > 2 => chars[end - 2],
        '\'' | '"' => return None,
        _ => chars[end - 1],
    };
    Some((last, false))
}

/// A character of a plain word that unbash ends before `(`: none that starts an extended glob or an array.
fn function_name_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | ':' | '/')
}

pub(super) fn plain(c: char) -> bool {
    !c.is_control() && c != '\u{feff}'
}

/// A character kept as written inside quotes: a plain one, a line break or a tab.
pub(super) fn quoted_plain(c: char) -> bool {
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
/// an arithmetic expansion `$((…))`, or a command substitution `$(…)` without the word `case`, whose script is added to
/// `scripts`. `None` for every other form (ANSI-C and locale quoting, `${ …; }` and `${| …; }` substitutions).
fn expansion(chars: &[char], start: usize, quoted: bool, scripts: &mut Vec<String>) -> Option<usize> {
    let rest = &chars[start + 1..];
    match rest.first() {
        None => Some(1),
        Some(c) if c.is_ascii_alphabetic() || *c == '_' => Some(
            1 + rest
                .iter()
                .take_while(|c| c.is_ascii_alphanumeric() || **c == '_')
                .count(),
        ),
        Some(c) if c.is_ascii_digit() || matches!(c, '@' | '?' | '$' | '#' | '-' | '!' | '*') => Some(2),
        Some(' ' | '\t' | '\n' | ';' | '&' | '|' | ')') if !quoted => Some(1),
        Some('"' | '\'') if quoted => Some(1),
        Some('{') if rest.get(1) == Some(&'{') => github_end(&rest[2..]).map(|close| close + 5),
        Some('{') if !matches!(rest.get(1), Some(' ' | '\t' | '\n' | '|' | '}') | None) => {
            parameter_end(&rest[1..]).map(|close| close + 3)
        }
        Some('(') if rest.get(1) == Some(&'(') => Some(span::arithmetic_end(chars, start + 1)? - start),
        Some('(') => {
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
