//! JavaScript's `localeCompare` without a locale: ICU's root collation, which English and most languages use as it is.
//! Text of ASCII characters, which nearly every path is, is compared here; the rest goes to the ICU4X collator.
//! Node takes its order from the language of the user's shell, so a run in a language with letters of its own (Swedish,
//! Estonian) sorted some paths otherwise; here the order is the same for everyone.
use icu_collator::{Collator, CollatorBorrowed, options::CollatorOptions};
use std::cmp::Ordering;
use std::sync::OnceLock;

/// The ASCII characters with a weight, in the root collation's order; the other control characters count for nothing.
const ORDER: &[u8] = b"\t\n\x0b\x0c\r _-,;:!?.'\"()[]{}@*/\\&#%`^+<=>|~$0123456789abcdefghijklmnopqrstuvwxyz";

const WEIGHTS: [u8; 128] = weights();

const fn weights() -> [u8; 128] {
    let mut weights = [0; 128];
    let mut at = 0;
    while at < ORDER.len() {
        let letter = ORDER[at];
        weights[letter as usize] = at as u8 + 1;
        weights[letter.to_ascii_uppercase() as usize] = at as u8 + 1;
        at += 1;
    }
    weights
}

fn weighed(text: &str) -> impl Iterator<Item = (u8, bool)> {
    text.bytes()
        .map(|byte| (WEIGHTS[usize::from(byte)], byte.is_ascii_uppercase()))
        .filter(|(weight, _)| *weight > 0)
}

/// By letter first; of texts with the same letters, the one with the lower case letter where they first differ.
fn ascii(left: &str, right: &str) -> Ordering {
    let letters = weighed(left)
        .map(|(weight, _)| weight)
        .cmp(weighed(right).map(|(weight, _)| weight));
    letters.then_with(|| {
        weighed(left)
            .map(|(_, upper)| upper)
            .cmp(weighed(right).map(|(_, upper)| upper))
    })
}

fn root() -> &'static CollatorBorrowed<'static> {
    static ROOT: OnceLock<CollatorBorrowed<'static>> = OnceLock::new();
    ROOT.get_or_init(|| {
        Collator::try_new(Default::default(), CollatorOptions::default()).expect("the root collation is built in")
    })
}

/// `left.localeCompare(right)`.
pub fn locale_compare(left: &str, right: &str) -> Ordering {
    if left == right {
        Ordering::Equal
    } else if left.is_ascii() && right.is_ascii() {
        ascii(left, right)
    } else {
        root().compare(left, right)
    }
}

#[cfg(test)]
mod tests {
    use super::{locale_compare, root};
    use std::cmp::Ordering::{Equal, Greater, Less};

    #[test]
    fn letters_come_before_their_case() {
        assert_eq!(locale_compare("a", "B"), Less);
        assert_eq!(locale_compare("a", "A"), Less);
        assert_eq!(locale_compare("Ab", "aa"), Greater);
        assert_eq!(locale_compare("aB", "Ab"), Less);
        assert_eq!(locale_compare("./a es6 false", "./a-b es6 false"), Less);
        assert_eq!(locale_compare("a\0b", "ab"), Equal);
        assert_eq!(locale_compare("", "a"), Less);
    }

    #[test]
    fn accents_come_between_letter_and_case() {
        assert_eq!(locale_compare("é", "e"), Greater);
        assert_eq!(locale_compare("é", "f"), Less);
        assert_eq!(locale_compare("é", "E"), Greater);
    }

    #[test]
    fn the_short_way_agrees_with_the_collator() {
        let printable: Vec<char> = (9..=13).chain(32..127).map(char::from).collect();
        for left in &printable {
            for right in &printable {
                for (one, other) in [("", ""), ("a", "b"), ("b", "a"), ("x", "X")] {
                    let (one, other) = (format!("{left}{one}"), format!("{right}{other}"));
                    assert_eq!(
                        locale_compare(&one, &other),
                        root().compare(&one, &other),
                        "{one:?} {other:?}"
                    );
                }
            }
        }
    }
}
