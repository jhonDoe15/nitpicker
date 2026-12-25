//! The two regular expressions the Node sibling scan runs over a file's text, matched as JavaScript matches them
//! with the `m` and `u` flags: `\w` and `\b` are ASCII, `\s` is JavaScript's white space and line terminator set.
//! - re-exporting: `/\bexport\s*(?:\*|\{|=|default\s+[\w$.]+\s*(?:;|$))/mu`
//! - template loads: the prefixes captured by `/\b(?:import|require)\s*\(\s*`([^`$]*)/gu`

fn is_word(unit: u16) -> bool {
    u8::try_from(unit).is_ok_and(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}

fn is_space(unit: u16) -> bool {
    matches!(
        unit,
        9..=13 | 32 | 0xA0 | 0x1680 | 0x2000..=0x200A | 0x2028 | 0x2029 | 0x202F | 0x205F | 0x3000 | 0xFEFF
    )
}

fn is_line_terminator(unit: u16) -> bool {
    matches!(unit, 10 | 13 | 0x2028 | 0x2029)
}

fn starts_with(text: &[u16], at: usize, word: &str) -> bool {
    text.get(at..at + word.len())
        .is_some_and(|slice| slice.iter().copied().eq(word.bytes().map(u16::from)))
}

fn spaces_from(text: &[u16], at: usize) -> usize {
    at + text[at..].iter().take_while(|&&unit| is_space(unit)).count()
}

/// `\b` before a word character at `at`.
fn word_starts(text: &[u16], at: usize) -> bool {
    at == 0 || !is_word(text[at - 1])
}

/// `default\s+[\w$.]+\s*(?:;|$)` from `at`.
fn default_name(text: &[u16], at: usize) -> bool {
    let after_default = at + "default".len();
    let name = spaces_from(text, after_default);
    if name == after_default {
        return false;
    }
    let name_end = name
        + text[name..]
            .iter()
            .take_while(|&&unit| is_word(unit) || unit == u16::from(b'$') || unit == 46)
            .count();
    if name_end == name {
        return false;
    }
    let run_end = spaces_from(text, name_end);
    (name_end..=run_end).any(|at| at == text.len() || is_line_terminator(text[at])) || text.get(run_end) == Some(&59)
}

pub fn reexports(text: &[u16]) -> bool {
    (0..text.len()).any(|at| {
        if !starts_with(text, at, "export") || !word_starts(text, at) {
            return false;
        }
        let next = spaces_from(text, at + "export".len());
        match text.get(next) {
            Some(&(42 | 123 | 61)) => true,
            _ => starts_with(text, next, "default") && default_name(text, next),
        }
    })
}

/// The match of `\b(?:import|require)\s*\(\s*`` at `at`: where its capture starts.
fn template_load(text: &[u16], at: usize) -> Option<usize> {
    if !word_starts(text, at) {
        return None;
    }
    let after = ["import", "require"]
        .iter()
        .find(|word| starts_with(text, at, word))
        .map(|word| at + word.len())?;
    let paren = spaces_from(text, after);
    if text.get(paren) != Some(&40) {
        return None;
    }
    let tick = spaces_from(text, paren + 1);
    (text.get(tick) == Some(&96)).then_some(tick + 1)
}

pub fn template_prefixes(text: &[u16]) -> Vec<Vec<u16>> {
    let mut prefixes = Vec::new();
    let mut at = 0;
    while at < text.len() {
        match template_load(text, at) {
            Some(start) => {
                let end = start
                    + text[start..]
                        .iter()
                        .take_while(|&&unit| unit != 96 && unit != 36)
                        .count();
                prefixes.push(text[start..end].to_vec());
                at = end.max(at + 1);
            }
            None => at += 1,
        }
    }
    prefixes
}
