//! Whether a text spells a word with no identifier character around it, for one word and for many at once.
use std::collections::HashSet;

fn in_word(character: char) -> bool {
    character.is_alphanumeric() || character == '_' || character == '$'
}

/// Whether the text spells the word with no identifier character around it.
pub fn has_word(text: &str, word: &str) -> bool {
    let part = |character: Option<char>| character.is_some_and(in_word);
    text.match_indices(word).any(|(at, _)| !part(text[..at].chars().next_back()) && !part(text[at + word.len()..].chars().next()))
}

/// Words looked for together, with the answers of `has_word`, in one pass over a text.
pub(super) struct Sought<'w> {
    whole: HashSet<&'w str>,
    /// Those with a character that `has_word` does not count as part of a name, such as `€`.
    broken: Vec<&'w str>,
}

impl<'w> Sought<'w> {
    pub(super) fn of(words: &'w HashSet<String>) -> Sought<'w> {
        let (whole, broken): (Vec<&str>, Vec<&str>) = words.iter().map(String::as_str).partition(|word: &&str| !word.is_empty() && word.chars().all(in_word));
        Sought { whole: whole.into_iter().collect(), broken }
    }

    pub(super) fn any_in(&self, text: &str) -> bool {
        text.split(|character| !in_word(character)).any(|word| self.whole.contains(word)) || self.broken.iter().any(|word| has_word(text, word))
    }
}

#[cfg(test)]
mod tests {
    use super::{Sought, has_word};

    #[test]
    fn looks_for_many_words_with_the_answers_of_one() {
        let texts = ["", "Box", "a.Box<T>", "Box$1 MyBox Box_ Box2", "x €Box", "Prix€ p", "aPrix€", "Prix€2", "(Größe)", "Größen", "a Box$Lid;", "Box.Lid"];
        for word in ["", "Box", "Prix€", "Größe", "Box$Lid", "Lid", "€"] {
            let words = [word.to_string()].into();
            for text in texts {
                assert_eq!(Sought::of(&words).any_in(text), has_word(text, word), "{word:?} in {text:?}");
            }
        }
    }
}
