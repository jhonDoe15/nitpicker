//! unbash's `scanAssignmentPrefix`: whether a word reads as `name=`, `name+=`, `name[index]=` or `name[index]+=`,
//! followed character by character while the word is read. Quotes, escapes and expansions end the name part, and are
//! skipped (not followed) inside an index.
use super::super::shell::Assignment;

const INVALID: i64 = -1;
const NAME_START: i64 = 0;
const NAME: i64 = 1;
const AFTER_INDEX: i64 = 2;
const AFTER_PLUS: i64 = 3;
const INDEX_BASE: i64 = 4;

pub(super) struct Scan(i64);

impl Scan {
    pub(super) fn new() -> Scan {
        Scan(NAME_START)
    }

    /// One plain character of the word at `at` (counted from the word's start).
    pub(super) fn plain(&mut self, c: char, at: usize) {
        let state = self.0;
        if state < 0 {
            return;
        }
        let is_start = c.is_ascii_alphabetic() || c == '_';
        let operator = -(at as i64) - 2;
        self.0 = if state >= INDEX_BASE {
            match c {
                '[' => state + 1,
                ']' if state - 1 == INDEX_BASE => AFTER_INDEX,
                ']' => state - 1,
                _ => state,
            }
        } else if state == NAME_START {
            if is_start { NAME } else { INVALID }
        } else if state == NAME {
            match c {
                _ if is_start || c.is_ascii_digit() => NAME,
                '[' => INDEX_BASE + 1,
                '+' => AFTER_PLUS,
                '=' => operator,
                _ => INVALID,
            }
        } else if state == AFTER_INDEX {
            match c {
                '+' => AFTER_PLUS,
                '=' => operator,
                _ => INVALID,
            }
        } else if c == '=' {
            operator
        } else {
            INVALID
        };
    }

    /// A quote, escape or expansion: it ends the name part, and is skipped inside an index.
    pub(super) fn special(&mut self) {
        if (0..INDEX_BASE).contains(&self.0) {
            self.0 = INVALID;
        }
    }

    /// Where the `=` of the assignment is, counted from the word's start.
    pub(super) fn operator(&self) -> Option<usize> {
        (self.0 < INVALID).then(|| (-self.0 - 2) as usize)
    }

    /// Whether the word ended inside an index, where unbash may read it again with the subscript's metacharacters.
    pub(super) fn in_index(&self) -> bool {
        self.0 >= INDEX_BASE
    }
}

/// unbash's `parseAssignment` of a word whose `=` is the `at`-th character: the name before `+=` or `[index]`, and
/// the value read again as a word on its own (none for an array).
pub(in super::super) fn assignment(text: &str, at: usize) -> Option<Assignment> {
    let chars: Vec<char> = text.chars().collect();
    let mut name_end = at;
    if at >= 1 && chars[at - 1] == '+' {
        name_end = at - 1;
    }
    if let Some(bracket) = chars
        .iter()
        .position(|&c| c == '[')
        .filter(|&bracket| bracket > 0 && bracket < name_end)
    {
        if chars[..=at]
            .iter()
            .rposition(|&c| c == ']')
            .is_some_and(|close| close > bracket)
        {
            name_end = bracket;
        }
    }
    let name: String = chars[..name_end].iter().collect();
    let rest = &chars[at + 1..];
    if rest.first() == Some(&'(') && rest.last() == Some(&')') {
        return Some(Assignment { name, value: None });
    }
    if rest.first() == Some(&'(') {
        return None;
    }
    let (value, end) = super::word(rest, 0)?;
    (end == rest.len()).then_some(Assignment {
        name,
        value: Some(value),
    })
}
