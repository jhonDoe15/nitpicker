//! Where the spans unbash reads as one piece end: an array or extended glob `(…)` inside a word (its
//! `findClosingShellDelimiter`), an arithmetic expansion or command `((…))` (`scanArithmeticBody`), a C-style `for`
//! header (`readCStyleForExprs`), the regular expression after `=~` in a test (`readTestRegexWord`) and brace
//! expansions. knip reads no command inside any of them, so only their ends matter; forms whose end this port is not
//! sure of are refused.
use super::super::shell::Word;
use super::substitution::substitution_end;
use super::{backquoted, double_quoted, expansion, plain, quoted_plain};

/// Far below the depth at which unbash's arithmetic parser would run out of stack.
const MAX_ARITHMETIC_PARENS: usize = 32;

fn metachar(c: char) -> bool {
    matches!(c, '|' | '&' | ';' | '(' | ')' | '<' | '>' | ' ' | '\t' | '\n')
}

/// Where the `)` closing the `(` before `start` is: quotes (without `\`), `$$`, `${…}`, command substitutions and
/// nested parentheses are followed, and `#` comments that start a word when `comments` (arrays). Escapes,
/// backquotes, `<(` and `>(` are refused.
pub(super) fn group_end(chars: &[char], start: usize, comments: bool) -> Option<usize> {
    let mut closers = vec![')'];
    let mut word_start = true;
    let mut at = start;
    while let Some(&c) = chars.get(at) {
        let next = chars.get(at + 1).copied();
        match c {
            '\\' | '`' => return None,
            '#' if comments && closers.len() == 1 && word_start => {
                while chars.get(at).is_some_and(|&c| c != '\n') {
                    at += 1;
                }
                continue;
            }
            '\'' => {
                let close = chars[at + 1..].iter().position(|&c| c == '\'')? + at + 1;
                chars[at + 1..close]
                    .iter()
                    .all(|&c| quoted_plain(c) && c != '\\')
                    .then_some(())?;
                at = close + 1;
                word_start = false;
                continue;
            }
            '"' => {
                at = quoted_end(chars, at + 1)?;
                word_start = false;
                continue;
            }
            '$' if next == Some('(') => {
                (chars.get(at + 2) != Some(&'(')).then_some(())?;
                at = substitution_after(chars, at)?;
                word_start = false;
                continue;
            }
            '<' | '>' if next == Some('(') => return None,
            '$' if next == Some('$') => {
                at += 2;
                word_start = false;
                continue;
            }
            '$' if next == Some('{') => {
                closers.push('}');
                at += 2;
                word_start = false;
                continue;
            }
            _ if !quoted_plain(c) => return None,
            _ => {}
        }
        let expected = *closers.last()?;
        if expected == ')' && c == '(' {
            closers.push(')');
        } else if c == expected {
            closers.pop();
            if closers.is_empty() {
                return Some(at);
            }
            word_start = false;
            at += 1;
            continue;
        }
        word_start = metachar(c);
        at += 1;
    }
    None
}

/// The index after the command substitution `$(…)` at `at`, whose script knip does not read here; one holding the word
/// `case` is refused (unbash's scanner may end it early there).
fn substitution_after(chars: &[char], at: usize) -> Option<usize> {
    let close = substitution_end(&chars[at + 2..])? + at + 2;
    let script: String = chars[at + 2..close].iter().collect();
    (!script.contains("case")).then_some(close + 1)
}

/// The index after the `"` closing double-quoted text starting at `start` (after its `"`), as unbash's `skipDQ` skips
/// it: plain characters, `$` not before `(`, and `${…}` of plain characters.
fn quoted_end(chars: &[char], start: usize) -> Option<usize> {
    let mut at = start;
    loop {
        let c = *chars.get(at)?;
        match c {
            '"' => return Some(at + 1),
            '\\' | '`' => return None,
            '$' if chars.get(at + 1) == Some(&'(') => return None,
            '$' if chars.get(at + 1) == Some(&'{') => {
                let inner = chars[at + 2..].iter().position(|&c| c == '}')? + at + 2;
                let simple = |c: &char| quoted_plain(*c) && !matches!(c, '\\' | '\'' | '"' | '{' | '$' | '`');
                chars[at + 2..inner].iter().all(simple).then_some(())?;
                at = inner + 1;
            }
            _ if !quoted_plain(c) => return None,
            _ => at += 1,
        }
    }
}

/// The index after the `))` closing an arithmetic `((` at `open`. Nested `$((…))`, parentheses, `${…}` of plain
/// characters and command substitutions without the word `case` are followed (knip reads no script inside); quotes,
/// escapes, backquotes, line breaks, other `${`, `<(` and `>(` are refused, and so is a `)` that closes the first `(`
/// alone (unbash then reads no arithmetic there).
pub(crate) fn arithmetic_end(chars: &[char], open: usize) -> Option<usize> {
    let mut depth = 1;
    let mut parens = 0;
    let mut parent = 0;
    let mut outer: Vec<usize> = Vec::new();
    let mut opened = 0;
    let mut at = open + 2;
    while let Some(&c) = chars.get(at) {
        let next = chars.get(at + 1).copied();
        match c {
            '\\' | '\'' | '"' | '`' | '\n' => return None,
            '$' if next == Some('(') && chars.get(at + 2).is_some_and(|&c| c != '(') => {
                at = substitution_after(chars, at)?;
                continue;
            }
            '<' | '>' if next == Some('(') => return None,
            '$' if next == Some('{') => {
                let close = chars[at + 2..].iter().position(|&c| c == '}')? + at + 2;
                let simple = |c: &char| plain(*c) && !matches!(c, '$' | '{' | '(' | ')' | '\'' | '"' | '\\' | '`');
                chars[at + 2..close].iter().all(simple).then_some(())?;
                at = close + 1;
                continue;
            }
            '(' => {
                opened += 1;
                if opened > MAX_ARITHMETIC_PARENS {
                    return None;
                }
                if chars[at - 1] == '$' && next == Some('(') {
                    if depth == 1 {
                        parent = parens;
                    } else {
                        outer.push(parens);
                    }
                    depth += 1;
                    parens = 0;
                    at += 2;
                    continue;
                }
                parens += 1;
            }
            ')' if parens > 0 => parens -= 1,
            ')' if next == Some(')') => {
                depth -= 1;
                if depth == 0 {
                    return Some(at + 2);
                }
                parens = if depth == 1 { parent } else { outer.pop()? };
                at += 2;
                continue;
            }
            ')' if depth == 1 => return None,
            _ if !plain(c) && c != '\t' => return None,
            _ => {}
        }
        at += 1;
    }
    None
}

/// The index after a C-style `for` header whose first `(` ends before `start`: blanks, an optional second `(`, then
/// text with balanced parentheses up to the `)` that closes it, blanks and an optional `)`. Quotes, line breaks and
/// control characters are refused.
pub(crate) fn for_header_end(chars: &[char], start: usize) -> Option<usize> {
    let blanks = |at: usize| at + chars[at..].iter().take_while(|&&c| c == ' ' || c == '\t').count();
    let mut at = blanks(start);
    if chars.get(at) == Some(&'(') {
        at += 1;
    }
    let mut depth = 1;
    while let Some(&c) = chars.get(at) {
        match c {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    let after = blanks(at + 1);
                    return Some(if chars.get(after) == Some(&')') {
                        after + 1
                    } else {
                        after
                    });
                }
            }
            '\'' | '"' | '\n' => return None,
            _ if !plain(c) && c != '\t' => return None,
            _ => {}
        }
        at += 1;
    }
    None
}

/// The index after the regular expression of `=~` starting at `start` (after blanks): parentheses group anything
/// but line breaks; outside them it ends before a blank, `;`, `&`, `)`, `<` or `>`. Quotes and expansions are read as
/// in a word; `<(`, `>(` and `\` before a line break are refused.
pub(crate) fn regex_end(chars: &[char], start: usize) -> Option<usize> {
    let mut depth = 0;
    let mut at = start;
    let mut ignored = Word {
        text: String::new(),
        value: String::new(),
        scripts: Vec::new(),
        assign: None,
    };
    while let Some(&c) = chars.get(at) {
        match c {
            '(' => depth += 1,
            '\\' => {
                if chars.get(at + 1) == Some(&'\n') {
                    return None;
                }
                at += 2;
                continue;
            }
            '\'' => {
                let ansi_c = at > start && chars[at - 1] == '$';
                let open = at;
                at += 1;
                while chars.get(at)? != &'\'' {
                    if ansi_c && chars[at] == '\\' {
                        at += 1;
                    }
                    at += 1;
                }
                chars[open + 1..at].iter().all(|&c| quoted_plain(c)).then_some(())?;
                at += 1;
                continue;
            }
            '"' => {
                at = double_quoted(chars, at + 1, &mut ignored.value, &mut ignored.scripts)?;
                continue;
            }
            '`' => {
                at = backquoted(chars, at, false, &mut ignored.value, &mut ignored.scripts)?;
                continue;
            }
            '\n' => return None,
            _ if !plain(c) && c != '\t' => return None,
            ')' if depth > 0 => depth -= 1,
            _ if depth > 0 => {}
            '$' if chars.get(at + 1) == Some(&'\'') => at = super::ansi_c::quoted(chars, at + 2)?.1 - 1,
            '$' => {
                at += expansion(chars, at, false, &mut ignored.scripts)?;
                continue;
            }
            '<' | '>' if chars.get(at + 1) == Some(&'(') => return None,
            _ if metachar(c) && c != '|' => break,
            _ => {}
        }
        at += 1;
    }
    Some(at)
}

/// The index after a `{` in a word: after the whole brace expansion (kept as written) when unbash reads one there,
/// else after the `{` alone. `None` when the expansion holds anything but plain characters, `$NAME` and braces.
pub(super) fn brace_end(chars: &[char], start: usize) -> Option<usize> {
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
