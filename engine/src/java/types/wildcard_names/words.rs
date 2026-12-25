//! Whether a text spells a word with no identifier character around it, for one word and for many at once.
use rustc_hash::FxHashSet;
use std::collections::HashSet;

fn in_word(character: char) -> bool {
    character.is_alphanumeric() || character == '_' || character == '$'
}

/// By byte: whether it may belong to a character that `in_word` counts. Every byte past ASCII may.
const PART: [bool; 256] = {
    let mut part = [false; 256];
    let mut byte = 0;
    while byte < 256 {
        let ascii = byte as u8;
        part[byte] = ascii >= 128 || ascii.is_ascii_alphanumeric() || ascii == b'_' || ascii == b'$';
        byte += 1;
    }
    part
};

/// Whether the text spells the word with no identifier character around it.
pub fn has_word(text: &str, word: &str) -> bool {
    let part = |character: Option<char>| character.is_some_and(in_word);
    text.match_indices(word)
        .any(|(at, _)| !part(text[..at].chars().next_back()) && !part(text[at + word.len()..].chars().next()))
}

/// Words looked for together, with the answers of `has_word`, in one pass over a text.
pub(super) struct Sought<'w> {
    whole: FxHashSet<&'w str>,
    /// By byte: whether a word of `whole` starts with it.
    starts: [bool; 256],
    /// Those with a character that `has_word` does not count as part of a name, such as `€`.
    broken: Vec<&'w str>,
}

impl<'w> Sought<'w> {
    pub(super) fn of(words: &'w HashSet<String>) -> Sought<'w> {
        let (whole, broken): (Vec<&str>, Vec<&str>) = words
            .iter()
            .map(String::as_str)
            .partition(|word: &&str| !word.is_empty() && word.chars().all(in_word));
        let mut starts = [false; 256];
        for word in &whole {
            starts[usize::from(word.as_bytes()[0])] = true;
        }
        Sought {
            whole: whole.into_iter().collect(),
            starts,
            broken,
        }
    }

    pub(super) fn any_in(&self, text: &str) -> bool {
        self.whole_in(text) || self.broken.iter().any(|word| has_word(text, word))
    }

    fn whole_in(&self, text: &str) -> bool {
        let bytes = text.as_bytes();
        let mut at = 0;
        while at < bytes.len() {
            if !PART[usize::from(bytes[at])] {
                at += 1;
                continue;
            }
            let start = at;
            while at < bytes.len() && PART[usize::from(bytes[at])] {
                at += 1;
            }
            let run = &text[start..at];
            let found = match run.is_ascii() {
                true => self.holds(run),
                false => run.split(|character| !in_word(character)).any(|word| self.holds(word)),
            };
            if found {
                return true;
            }
        }
        false
    }

    fn holds(&self, word: &str) -> bool {
        word.bytes().next().is_some_and(|first| self.starts[usize::from(first)]) && self.whole.contains(word)
    }
}

#[cfg(test)]
mod tests {
    use super::{Sought, has_word};

    #[test]
    fn looks_for_many_words_with_the_answers_of_one() {
        let texts = [
            "",
            "Box",
            "a.Box<T>",
            "Box$1 MyBox Box_ Box2",
            "x €Box",
            "Prix€ p",
            "aPrix€",
            "Prix€2",
            "(Größe)",
            "Größen",
            "a Box$Lid;",
            "Box.Lid",
        ];
        for word in ["", "Box", "Prix€", "Größe", "Box$Lid", "Lid", "€"] {
            let words = [word.to_string()].into();
            for text in texts {
                assert_eq!(
                    Sought::of(&words).any_in(text),
                    has_word(text, word),
                    "{word:?} in {text:?}"
                );
            }
        }
    }

    #[test]
    fn finds_any_of_several_words() {
        let words = ["Box", "lid", "Größe", "€uro"].map(String::from).into();
        let sought = Sought::of(&words);
        for text in ["a Box", "(lid)", "x.Größe", "a €uro", "Bo Box"] {
            assert!(sought.any_in(text), "{text}");
        }
        for text in ["Boxes", "lids", "Größen", "Lid box", "Ä B l", ""] {
            assert!(!sought.any_in(text), "{text}");
        }
    }
}
