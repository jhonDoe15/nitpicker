//! refa's `UnicodeSet`: the single characters of a class and, apart, its strings of other lengths than one, each
//! kept case folded when case is ignored.
use super::CharSet;
use super::tables::Folding;
use std::collections::BTreeSet;

#[derive(Clone)]
pub struct UnicodeSet {
    pub chars: CharSet,
    /// The canonical words of the `accept` string set.
    pub words: BTreeSet<Vec<u32>>,
    pub folding: Option<&'static Folding>,
}

impl PartialEq for UnicodeSet {
    fn eq(&self, other: &UnicodeSet) -> bool {
        self.chars == other.chars && self.words == other.words
    }
}

impl UnicodeSet {
    pub fn of_chars(chars: CharSet) -> UnicodeSet {
        UnicodeSet {
            chars,
            words: BTreeSet::new(),
            folding: None,
        }
    }

    /// The set of the given characters and words, the words folded to their canonical form.
    pub fn with_words(
        chars: CharSet,
        words: impl IntoIterator<Item = Vec<u32>>,
        folding: Option<&'static Folding>,
    ) -> UnicodeSet {
        let canonical = |word: Vec<u32>| {
            word.into_iter()
                .map(|code| folding.map_or(code, |folding| folding.canonical(code)))
                .collect()
        };
        UnicodeSet {
            chars,
            words: words.into_iter().map(canonical).collect(),
            folding,
        }
    }

    fn folding_of(&self, other: &UnicodeSet) -> Option<&'static Folding> {
        self.folding.or(other.folding)
    }

    pub fn union(&self, other: &UnicodeSet) -> UnicodeSet {
        let words = self.words.union(&other.words).cloned().collect();
        UnicodeSet {
            chars: self.chars.union(&other.chars),
            words,
            folding: self.folding_of(other),
        }
    }

    pub fn intersect(&self, other: &UnicodeSet) -> UnicodeSet {
        let words = self.words.intersection(&other.words).cloned().collect();
        UnicodeSet {
            chars: self.chars.intersect(&other.chars),
            words,
            folding: self.folding_of(other),
        }
    }

    pub fn without(&self, other: &UnicodeSet) -> UnicodeSet {
        let words = self.words.difference(&other.words).cloned().collect();
        UnicodeSet {
            chars: self.chars.without(&other.chars),
            words,
            folding: self.folding_of(other),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.chars.is_empty() && self.words.is_empty()
    }

    pub fn is_subset_of(&self, other: &UnicodeSet) -> bool {
        self.chars.is_subset_of(&other.chars) && self.words.is_subset(&other.words)
    }

    pub fn is_disjoint_with(&self, other: &UnicodeSet) -> bool {
        self.chars.is_disjoint_with(&other.chars) && self.words.is_disjoint(&other.words)
    }

    pub fn has_empty_word(&self) -> bool {
        self.words.contains(&Vec::new())
    }

    /// `accept.wordSets`: each word as the set of each of its characters, case variants included.
    pub fn word_sets(&self) -> Vec<Vec<CharSet>> {
        let set = |code: u32| match self.folding.and_then(|folding| folding.orbit(code)) {
            Some(orbit) => CharSet::of_chars(self.chars.max, orbit.iter().copied()),
            None => CharSet::of_chars(self.chars.max, [code]),
        };
        self.words
            .iter()
            .map(|word| word.iter().map(|code| set(*code)).collect())
            .collect()
    }

    /// `getLengthRange()`: the shortest and longest member, `None` for the empty set.
    pub fn length_range(&self) -> Option<(f64, f64)> {
        let lengths = self
            .words
            .iter()
            .map(|word| word.len() as f64)
            .chain((!self.chars.is_empty()).then_some(1.0));
        lengths.fold(None, |range, length| match range {
            None => Some((length, length)),
            Some((low, high)) => Some((f64::min(low, length), f64::max(high, length))),
        })
    }
}
