//! Which files of the project mention a name.
use super::workspace::Workspace;
use super::written;
use rayon::prelude::*;
use rustc_hash::{FxBuildHasher, FxHashSet};
use std::collections::HashSet;
use std::hash::BuildHasher;
use std::path::PathBuf;

pub struct Index {
    files: Vec<(PathBuf, Vec<u32>)>,
    /// The names of the functions that wait for work they are given, as far as they are known.
    pub helpers: HashSet<String>,
    pub workspace: Workspace,
}

fn hash(word: &str) -> u32 {
    FxBuildHasher.hash_one(word) as u32
}

fn is_letter(letter: char) -> bool {
    letter.is_alphanumeric() || letter == '_' || letter == '$'
}

/// Whether the byte is in a word, or in a character that only its whole says that of.
fn may_be_letter(byte: &u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'$') || !byte.is_ascii()
}

/// The hashes of the words of a text, without words of one letter. Nearly every word is plain ASCII, so the text is cut
/// by its bytes, and only the other pieces by their characters.
fn hashes(text: &str) -> FxHashSet<u32> {
    let mut found = FxHashSet::default();
    let mut rest = text;
    while let Some(start) = rest.as_bytes().iter().position(may_be_letter) {
        rest = &rest[start..];
        let end = rest.as_bytes().iter().position(|byte| !may_be_letter(byte));
        let (piece, after) = rest.split_at(end.unwrap_or(rest.len()));
        rest = after;
        if piece.is_ascii() {
            found.extend((piece.len() > 1).then(|| hash(piece)));
        } else {
            let words = piece.split(|letter| !is_letter(letter)).filter(|word| word.len() > 1);
            found.extend(words.map(hash));
        }
    }
    found
}

impl Index {
    pub fn of(files: Vec<PathBuf>) -> Index {
        let read = |file: PathBuf| {
            let text = written(&file)?;
            let mut found: Vec<u32> = hashes(&text).into_iter().collect();
            found.sort_unstable();
            Some((file, found))
        };
        let workspace = Workspace::of(&files);
        Index {
            files: files.into_par_iter().filter_map(read).collect(),
            helpers: HashSet::new(),
            workspace,
        }
    }

    pub fn may_help(&self, name: &str) -> bool {
        self.helpers.contains(name)
    }

    /// The files that hold every word of `name`.
    pub fn mentions(&self, name: &str) -> impl Iterator<Item = &PathBuf> {
        let wanted = hashes(name);
        let holds = move |found: &[u32]| wanted.iter().all(|word| found.binary_search(word).is_ok());
        self.files
            .iter()
            .filter(move |(_, found)| holds(found))
            .map(|(file, _)| file)
    }
}

#[cfg(test)]
mod tests {
    use super::{hash, hashes};
    use std::collections::BTreeSet;

    #[test]
    fn a_text_is_cut_into_its_words_whatever_their_script() {
        let text = "a withTimeout($wait_2)—gr\u{fc}n\u{2026}b\u{3bb}c 'x' d\u{e9}";
        let words = ["withTimeout", "$wait_2", "gr\u{fc}n", "b\u{3bb}c", "d\u{e9}"];
        let found: BTreeSet<u32> = hashes(text).into_iter().collect();
        assert_eq!(found, words.into_iter().map(hash).collect());
        assert!(hashes("a + b").is_empty());
    }
}
