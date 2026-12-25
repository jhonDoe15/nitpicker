//! What the other elements of a class hold together, kept so that each element is checked against the rest without
//! uniting the rest again: a character is held by the rest where the characters hold it or two elements do.
use crate::typescript::rules::regexp::analysis::chars::CharSet;
use crate::typescript::rules::regexp::analysis::chars::unicode_set::UnicodeSet;
use crate::typescript::rules::regexp::ast::Id;
use crate::typescript::rules::regexp::run::Run;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

pub struct Cover {
    chars: CharSet,
    words: BTreeSet<Vec<u32>>,
}

impl Cover {
    /// The cover of the characters and of the elements not yet reported, each of which is one of the elements.
    pub fn new(run: &Run, elements: &[Id], reported: &[Id], characters: &UnicodeSet) -> Cover {
        let sets: Vec<Rc<UnicodeSet>> = elements
            .iter()
            .filter(|at| !reported.contains(at))
            .map(|at| run.analysis.set(*at))
            .collect();
        let max = sets
            .iter()
            .fold(characters.chars.max, |max, set| max.max(set.chars.max));
        let twice = CharSet::covered_twice(max, sets.iter().map(|set| &set.chars));
        let mut counts: BTreeMap<&Vec<u32>, usize> = BTreeMap::new();
        for word in sets.iter().flat_map(|set| set.words.iter()) {
            *counts.entry(word).or_default() += 1;
        }
        let twice_words = counts
            .into_iter()
            .filter(|(_, count)| *count >= 2)
            .map(|(word, _)| word.clone());
        Cover {
            chars: characters.chars.union(&twice),
            words: characters.words.iter().cloned().chain(twice_words).collect(),
        }
    }

    /// Whether the rest holds all of an element that is one of the elements not yet reported.
    pub fn holds(&self, element: &UnicodeSet) -> bool {
        element.chars.is_subset_of(&self.chars) && element.words.is_subset(&self.words)
    }
}
