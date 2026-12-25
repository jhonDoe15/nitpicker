//! The regular expressions `no-overflowing-backoff` builds from the text of a retry loop, matched by hand: they
//! use look-behind and the JavaScript meaning of `\s` and `\b`, which the `regex` crate does not have.
use crate::typescript::strings::is_space;

fn is_word(character: char) -> bool {
    character.is_ascii_alphanumeric() || character == '_'
}

/// `\b` at a byte offset.
fn at_boundary(text: &str, at: usize) -> bool {
    let before = text[..at].chars().next_back().is_some_and(is_word);
    let after = text[at..].chars().next().is_some_and(is_word);
    before != after
}

fn skip_spaces(text: &str, from: usize) -> usize {
    from + text[from..]
        .chars()
        .take_while(|character| is_space(*character))
        .map(char::len_utf8)
        .sum::<usize>()
}

/// The offsets `\s*` can leave a match at, from `from`: every whitespace prefix length.
fn after_spaces(text: &str, from: usize) -> Vec<usize> {
    let end = skip_spaces(text, from);
    text[from..end]
        .char_indices()
        .map(|(offset, _)| from + offset)
        .chain([end])
        .collect()
}

/// Every offset a search for `needle` can start a match at, overlapping ones included.
fn occurrences<'t>(text: &'t str, needle: &'t str) -> impl Iterator<Item = usize> + 't {
    text.char_indices()
        .map(|(at, _)| at)
        .filter(move |at| text[*at..].starts_with(needle))
}

/// `Math\.min\(\s*NAME\s*,`
fn min_first(text: &str, name: &str) -> bool {
    occurrences(text, "Math.min(").any(|at| {
        after_spaces(text, at + 9).into_iter().any(|start| {
            text[start..].starts_with(name) && text[skip_spaces(text, start + name.len())..].starts_with(',')
        })
    })
}

/// `Math\.min\([^,)]*,\s*NAME\s*\)`
fn min_last(text: &str, name: &str) -> bool {
    occurrences(text, "Math.min(").any(|at| {
        let from = at + 9;
        let Some(stop) = text[from..]
            .find([',', ')'])
            .map(|stop| from + stop)
            .filter(|stop| text[*stop..].starts_with(','))
        else {
            return false;
        };
        after_spaces(text, stop + 1).into_iter().any(|start| {
            text[start..].starts_with(name) && text[skip_spaces(text, start + name.len())..].starts_with(')')
        })
    })
}

/// `\bNAME\s*[<>]=?(?![<>])`
fn compared_after(text: &str, name: &str) -> bool {
    occurrences(text, name).any(|at| {
        let mut rest = text[skip_spaces(text, at + name.len())..].chars();
        at_boundary(text, at) && matches!(rest.next(), Some('<' | '>')) && !matches!(rest.next(), Some('<' | '>'))
    })
}

/// `(?<![<>])[<>]=?\s*NAME\b`
fn compared_before(text: &str, name: &str) -> bool {
    text.char_indices()
        .filter(|(_, character)| matches!(character, '<' | '>'))
        .any(|(at, _)| {
            if text[..at].ends_with(['<', '>']) {
                return false;
            }
            let after = at + 1;
            let starts = if text[after..].starts_with('=') {
                vec![after, after + 1]
            } else {
                vec![after]
            };
            starts
                .into_iter()
                .flat_map(|start| after_spaces(text, start))
                .any(|start| text[start..].starts_with(name) && at_boundary(text, start + name.len()))
        })
}

/// Whether the text of a loop bounds the exponent `name`: `Math.min` with it, or a comparison of it.
pub fn bounds_exponent(text: &str, name: &str) -> bool {
    min_first(text, name) || min_last(text, name) || compared_after(text, name) || compared_before(text, name)
}

/// `Math\.min\([^)]*\bNAME\b`
pub fn min_with_word(text: &str, name: &str) -> bool {
    occurrences(text, "Math.min(").any(|at| {
        let from = at + 9;
        let limit = text[from..].find(')').map_or(text.len(), |stop| from + stop);
        occurrences(&text[..limit], name)
            .any(|start| start >= from && at_boundary(text, start) && at_boundary(text, start + name.len()))
    })
}
