//! Whether a text has one of some words where they stand on their own: `load` is not in `reload`.
use super::Words;
use regex::bytes::{Regex, RegexBuilder};
use rustc_hash::{FxBuildHasher, FxHashSet};
use std::hash::BuildHasher;

/// Room for the pattern of all the words of a big project, in bytes.
const SIZE_LIMIT: usize = 256 << 20;

/// A byte above ASCII next to a word may be part of a name or not, so it counts as the end of the word.
fn is_part(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'$')
}

fn hash(name: &[u8]) -> u64 {
    FxBuildHasher.hash_one(name)
}

/// The hashes of the names in a text or in a word: `load-all` has two.
fn names_in(text: &str) -> impl Iterator<Item = u64> {
    let names = text.as_bytes().split(|byte| !is_part(*byte));
    names.filter(|name| !name.is_empty()).map(hash)
}

/// What the rounds ask about a text, read from it once: hundreds of words are looked up in every file, many times.
pub struct Outline {
    /// The hashes of all names in the text.
    names: FxHashSet<u64>,
    /// Whether the text may export something under a new name.
    pub renames: bool,
}

impl Outline {
    pub fn of(text: &str) -> Outline {
        Outline {
            names: names_in(text).collect(),
            renames: text.contains("export") && text.contains(" as ")
                || text.contains("export default")
                || text.contains("export const")
                || text.contains("exports"),
        }
    }
}

pub struct Mentions {
    names: Vec<u64>,
    /// The words that are more than a name, such as `load-all`, and the names in each: a text without them has no such
    /// word, which is much cheaper to see than with the pattern.
    others: Option<Regex>,
    parts: Vec<Vec<u64>>,
}

impl Mentions {
    pub fn of(words: &Words) -> Mentions {
        let (names, others): (Vec<&String>, Vec<&String>) = words
            .iter()
            .partition(|word| !word.is_empty() && word.bytes().all(is_part));
        let edge = |byte: Option<u8>, edge: &'static str| if byte.is_some_and(is_part) { edge } else { "" };
        let alone = |word: &&String| {
            let start = edge(word.bytes().next(), r"(?:^|[^\w$])");
            let end = edge(word.bytes().next_back(), r"(?:$|[^\w$])");
            format!("{start}{}{end}", regex::escape(word))
        };
        let any: Vec<String> = others.iter().map(alone).collect();
        let pattern = (!any.is_empty()).then(|| {
            RegexBuilder::new(&any.join("|"))
                .unicode(false)
                .size_limit(SIZE_LIMIT)
                .dfa_size_limit(SIZE_LIMIT)
                .build()
                .expect("escaped words are a valid pattern")
        });
        Mentions {
            names: names.into_iter().map(|name| hash(name.as_bytes())).collect(),
            parts: others.iter().map(|word| names_in(word).collect()).collect(),
            others: pattern,
        }
    }

    pub fn is_in(&self, text: &str, outline: &Outline) -> bool {
        let has = |name: &u64| outline.names.contains(name);
        let others = self.others.as_ref();
        self.names.iter().any(has)
            || self.parts.iter().any(|parts| parts.iter().all(has))
                && others.is_some_and(|words| words.is_match(text.as_bytes()))
    }
}
