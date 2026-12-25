//! `isPlacedInMarkup` for every value of a fragment in one pass each way, so a long `+` chain costs its length once
//! instead of once per value.
use super::parts::{Fragment, Part};
use crate::typescript::rules::support::view::Node;
use crate::typescript::strings::is_space;

/// Whether a run of text, trimmed, holds a newline, `=`, `;`, `{` or `}`, fed one character at a time in either
/// direction.
#[derive(Clone, Copy, Default)]
struct Run {
    marked: bool,
    seen_text: bool,
    newline_after_text: bool,
    inner_newline: bool,
}

impl Run {
    fn feed(&mut self, character: char) {
        if matches!(character, '=' | ';' | '{' | '}') {
            self.marked = true;
        }
        if !is_space(character) {
            self.seen_text = true;
            self.inner_newline |= self.newline_after_text;
        } else if character == '\n' && self.seen_text {
            self.newline_after_text = true;
        }
    }

    fn is_plain(self) -> bool {
        !self.marked && !self.inner_newline
    }
}

/// The literal text before a value: whether its last angle bracket opens a tag, and whether the run after its last
/// `>` is plain.
fn before_each(parts: &[Part]) -> Vec<(bool, bool)> {
    let (mut open, mut run, mut found) = (false, Run::default(), Vec::new());
    for part in parts {
        match part {
            Part::Value(_) => found.push((open, run.is_plain())),
            Part::Text(text) => {
                for character in text.chars() {
                    match character {
                        '<' => open = true,
                        '>' => (open, run) = (false, Run::default()),
                        _ => {}
                    }
                    if character != '>' {
                        run.feed(character);
                    }
                }
            }
        }
    }
    found
}

/// The literal text after a value: plain up to its first `<`, or only spaces when it has none.
fn after_each(parts: &[Part]) -> Vec<bool> {
    let (mut tag_follows, mut run, mut found) = (false, Run::default(), Vec::new());
    for part in parts.iter().rev() {
        match part {
            Part::Value(_) => found.push(if tag_follows { run.is_plain() } else { !run.seen_text }),
            Part::Text(text) => {
                for character in text.chars().rev() {
                    if character == '<' {
                        (tag_follows, run) = (true, Run::default());
                    } else {
                        run.feed(character);
                    }
                }
            }
        }
    }
    found.reverse();
    found
}

/// The values of `fragment` that sit inside a tag or as a whole text run between tags, in order.
pub fn placed_values<'s>(fragment: &Fragment<'s>) -> Vec<Node<'s>> {
    let values = fragment.parts.iter().filter_map(|part| {
        if let Part::Value(value) = part {
            Some(*value)
        } else {
            None
        }
    });
    let before = before_each(&fragment.parts);
    let after = after_each(&fragment.parts);
    values
        .zip(before)
        .zip(after)
        .filter(|((_, (open, plain_before)), plain_after)| *open || (*plain_before && *plain_after))
        .map(|((value, _), _)| value)
        .collect()
}
