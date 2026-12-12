//! Where a command substitution `$( … )` ends, found the way unbash's balanced scanner finds it, for the forms this
//! port reads: words, quotes, `\` pairs, line breaks, comments that start a word, parentheses and nested `$( … )`.
use super::{plain, quoted_plain};

/// Far below unbash's budget (256) for `$(` inside a command substitution.
const MAX_SUBSTITUTIONS: usize = 32;

/// Where the `)` closing a command substitution is in `chars` (its text after `$(`). Quotes, `\` pairs, nested
/// `$( … )` (also inside double quotes), other balanced parentheses and comments are followed, so a `)` inside them
/// does not close it. Refused: `((`, `$((`, `<(`, `>(`, `(` right after `(`, backquotes, `$\`, `${` inside double
/// quotes, and a line break after a here-document operator (unbash skips the body there).
pub(super) fn substitution_end(chars: &[char]) -> Option<usize> {
    scan(chars, &mut 0)
}

fn scan(chars: &[char], substitutions: &mut usize) -> Option<usize> {
    let mut after_paren: Vec<bool> = Vec::new();
    let mut word_start = true;
    let mut here_document = false;
    let mut at = 0;
    while let Some(&c) = chars.get(at) {
        match c {
            ')' => match after_paren.pop() {
                None => return Some(at),
                Some(start) => word_start = start,
            },
            '$' if chars.get(at + 1) == Some(&'(') => {
                opened(chars, at, substitutions)?;
                after_paren.push(false);
                word_start = true;
                at += 2;
                continue;
            }
            '(' if at > 0 && matches!(chars[at - 1], '<' | '>' | '(') || chars.get(at + 1) == Some(&'(') => {
                return None;
            }
            '(' => {
                let word_paren = at > 0 && matches!(chars[at - 1], '$' | '=' | '@' | '?' | '*' | '+' | '!');
                after_paren.push(!word_paren);
                word_start = true;
            }
            '`' => return None,
            '$' if chars.get(at + 1) == Some(&'\\') => return None,
            '\\' => {
                let next = *chars.get(at + 1)?;
                if next != '\n' {
                    plain(next).then_some(())?;
                    word_start = false;
                }
                at += 2;
                continue;
            }
            '\'' => {
                let close = chars[at + 1..].iter().position(|&c| c == '\'')? + at + 1;
                chars[at + 1..close].iter().copied().all(quoted_plain).then_some(())?;
                word_start = false;
                at = close + 1;
                continue;
            }
            '"' => {
                at = quoted_end(chars, at + 1, substitutions)?;
                word_start = false;
                continue;
            }
            '#' if word_start => {
                at += chars[at..].iter().position(|&c| c == '\n')?;
                continue;
            }
            '<' if chars.get(at + 1) == Some(&'<') => {
                let herestring = chars.get(at + 2) == Some(&'<');
                here_document |= !herestring;
                word_start = false;
                at += if herestring { 3 } else { 2 };
                continue;
            }
            '\n' if here_document => return None,
            ' ' | '\t' | '\n' | '|' | '&' | ';' | '<' | '>' => word_start = true,
            _ if !plain(c) => return None,
            _ => word_start = false,
        }
        at += 1;
    }
    None
}

/// Counts the `$(` at `chars[at]`; `None` for an arithmetic `$((` and past the budget.
fn opened(chars: &[char], at: usize, substitutions: &mut usize) -> Option<()> {
    *substitutions += 1;
    (chars.get(at + 2) != Some(&'(') && *substitutions <= MAX_SUBSTITUTIONS).then_some(())
}

/// The index after the closing `"` of a double-quoted text starting at `chars[start]` inside a command substitution:
/// `\` pairs are skipped and a nested `$( … )` is scanned on its own; `${` and backquotes are refused.
fn quoted_end(chars: &[char], start: usize, substitutions: &mut usize) -> Option<usize> {
    let mut at = start;
    while let Some(&c) = chars.get(at) {
        match c {
            '"' => return Some(at + 1),
            '\\' => {
                chars.get(at + 1).copied().filter(|c| quoted_plain(*c))?;
                at += 1;
            }
            '$' if chars.get(at + 1) == Some(&'(') => {
                opened(chars, at, substitutions)?;
                at += 2 + scan(&chars[at + 2..], substitutions)?;
            }
            '$' if chars.get(at + 1) == Some(&'{') => return None,
            '`' => return None,
            _ if !quoted_plain(c) => return None,
            _ => {}
        }
        at += 1;
    }
    None
}
