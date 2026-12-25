//! The declaration scanners of `color-text.mts`: `property: value` pairs in CSS text, found the way the global
//! regular expressions find them one after another.
use super::text::{Text, at, exact_word, skip_spaces, until};

const SIDES: [&str; 6] = ["top", "right", "bottom", "left", "block", "inline"];
const BOXES: [&str; 6] = [
    "background",
    "border",
    "outline",
    "column-rule",
    "text-decoration",
    "text-emphasis",
];
const PLAIN: [&str; 13] = [
    "color",
    "fill",
    "stroke",
    "stop-color",
    "flood-color",
    "lighting-color",
    "caret-color",
    "accent-color",
    "scrollbar-color",
    "box-shadow",
    "text-shadow",
    "filter",
    "mask-image",
];
const NAMED: [&str; 9] = [
    "color",
    "background-color",
    "background",
    "border-color",
    "fill",
    "stroke",
    "outline-color",
    "text-decoration-color",
    "caret-color",
];

#[derive(Clone, Copy, PartialEq)]
pub enum Scan {
    /// `cssDeclaration`: the property follows `;`, `{`, white space or the start.
    Css,
    /// `plainDeclaration`: the property follows `;`, `{` or the start, and white space.
    Plain,
}

fn is_word_or_dash(code: u32) -> bool {
    super::text::is_word(code, false) || code == u32::from(b'-')
}

/// Every end the property pattern can take at `index`.
fn property_ends(text: Text, index: usize) -> Vec<usize> {
    let mut ends = Vec::new();
    if let Some(dashes) = exact_word(text, index, "--") {
        let end = until(text, dashes, |code| !is_word_or_dash(code));
        if end > dashes {
            ends.push(end);
        }
    }
    for base in BOXES {
        let Some(end) = exact_word(text, index, base) else {
            continue;
        };
        let mut stems = vec![end];
        if base == "border" {
            for side in SIDES {
                let Some(side_end) = exact_word(text, end, "-").and_then(|dash| exact_word(text, dash, side)) else {
                    continue;
                };
                stems.push(side_end);
                stems.extend(
                    ["-start", "-end"]
                        .iter()
                        .filter_map(|part| exact_word(text, side_end, part)),
                );
            }
        }
        for stem in stems {
            ends.push(stem);
            ends.extend(
                ["-color", "-image"]
                    .iter()
                    .filter_map(|part| exact_word(text, stem, part)),
            );
        }
    }
    ends.extend(PLAIN.iter().filter_map(|word| exact_word(text, index, word)));
    ends
}

fn colon_after(text: Text, ends: &[usize]) -> Option<usize> {
    ends.iter()
        .map(|end| skip_spaces(text, *end))
        .find(|colon| at(text, *colon) == Some(u32::from(b':')))
}

fn is_opening(code: u32) -> bool {
    code == u32::from(b';') || code == u32::from(b'{')
}

/// Where the property of a declaration begins when a match starts at `start`.
fn property_starts(text: Text, start: usize, scan: Scan) -> Vec<usize> {
    let mut starts = Vec::new();
    let after = |at_index: usize| {
        if scan == Scan::Plain {
            skip_spaces(text, at_index)
        } else {
            at_index
        }
    };
    if start == 0 {
        starts.push(after(0));
    }
    let opened =
        at(text, start).is_some_and(|code| is_opening(code) || (scan == Scan::Css && super::text::is_space(code)));
    if opened {
        starts.push(after(start + 1));
    }
    starts
}

/// The values of `matchAll(declaration)`: the text after each colon up to the next `;`, `{` or `}`.
pub fn declared_values(text: Text, scan: Scan) -> Vec<(usize, usize)> {
    let mut values = Vec::new();
    let mut next = 0;
    while next <= text.len() {
        let found = (next..=text.len()).find_map(|start| {
            property_starts(text, start, scan)
                .into_iter()
                .find_map(|property| colon_after(text, &property_ends(text, property)))
        });
        let Some(colon) = found else { break };
        let end = until(text, colon + 1, |code| {
            matches!(char::from_u32(code), Some(';' | '{' | '}'))
        });
        values.push((colon + 1, end));
        next = end;
    }
    values
}

fn named_property_ends(text: Text, index: usize) -> Vec<usize> {
    NAMED.iter().filter_map(|word| exact_word(text, index, word)).collect()
}

/// The word of one `namedColorDeclaration` match that starts at `start`, and where the match ends.
fn named_match(text: Text, start: usize) -> Option<((usize, usize), usize)> {
    let opened = at(text, start).is_some_and(|code| is_opening(code) || super::text::is_space(code));
    [Some(0).filter(|_| start == 0), Some(start + 1).filter(|_| opened)]
        .into_iter()
        .flatten()
        .find_map(|property| {
            let colon = colon_after(text, &named_property_ends(text, property))?;
            let word_start = skip_spaces(text, colon + 1);
            let word_end = until(text, word_start, |code| {
                !char::from_u32(code).is_some_and(|character| character.is_ascii_alphabetic())
            });
            if word_end == word_start {
                return None;
            }
            let after_word = skip_spaces(text, word_end);
            let important = exact_word(text, after_word, "!important").map(|end| skip_spaces(text, end));
            let closes = |index: usize| index >= text.len() || matches!(char::from_u32(text[index]), Some(';' | '}'));
            [important, Some(after_word)]
                .into_iter()
                .flatten()
                .find(|index| closes(*index))
                .map(|end| ((word_start, word_end), end))
        })
}

/// The words of `matchAll(namedColorDeclaration)`.
pub fn named_values(text: Text) -> Vec<(usize, usize)> {
    let mut values = Vec::new();
    let mut next = 0;
    while next <= text.len() {
        let Some((word, end)) = (next..=text.len()).find_map(|start| named_match(text, start)) else {
            break;
        };
        values.push(word);
        next = end;
    }
    values
}
