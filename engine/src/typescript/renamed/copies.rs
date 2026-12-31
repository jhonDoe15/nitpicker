//! Which blanked files can hold a copy: those that share a run of tokens with another file, or repeat one themselves.
//! The copy detector only pairs equal runs of its smallest number of tokens, so it finds the same copies without the
//! rest. A file that shares a somewhat shorter run counts too, which is cheaper to tell.
use rayon::prelude::*;
use rustc_hash::FxHasher;
use std::hash::Hasher;

const BASE: u64 = 0x9e37_79b9_7f4a_7c15;
/// How long the compared runs are, as a part of the run asked for: shorter ones are fewer, longer ones tell more apart.
const SHORT: (usize, usize) = (3, 4);
const MARK: char = '\u{feff}';

fn is_word(character: char) -> bool {
    character.is_alphanumeric() || character == '_' || character == '$'
}

fn hashed(token: &str) -> u64 {
    let mut hasher = FxHasher::default();
    hasher.write(token.as_bytes());
    hasher.finish()
}

/// Whether each ASCII character is part of a word.
const WORD: [bool; 128] = {
    let mut words = [false; 128];
    let mut at = 0;
    while at < 128 {
        words[at] = (at as u8).is_ascii_alphanumeric() || at == b'_' as usize || at == b'$' as usize;
        at += 1;
    }
    words
};

/// Where the word that starts or goes on at `from` ends.
fn word_end(text: &str, from: usize) -> usize {
    let bytes = text.as_bytes();
    let mut at = from;
    loop {
        while at < bytes.len() && bytes[at] < 128 && WORD[bytes[at] as usize] {
            at += 1;
        }
        match text[at..].chars().next() {
            Some(character) if !character.is_ascii() && is_word(character) => at += character.len_utf8(),
            _ => return at,
        }
    }
}

/// The hash of every word and of every other character that is no white space. A token of the detector is one or more
/// of these, whichever way its parser splits the text.
fn tokens(text: &str, out: &mut Vec<u64>) {
    let mut at = 0;
    while let Some(character) = text[at..].chars().next() {
        let end = word_end(text, at);
        if end > at {
            out.push(hashed(&text[at..end]));
            at = end;
            continue;
        }
        at += character.len_utf8();
        if !character.is_whitespace() && character != MARK {
            out.push(u64::from(character).wrapping_mul(BASE));
        }
    }
}

/// The hash of every run of `length` tokens.
fn runs(tokens: &[u64], length: usize) -> impl Iterator<Item = u64> + '_ {
    let first = BASE.wrapping_pow(length as u32);
    let mut hash = 0u64;
    tokens.iter().enumerate().filter_map(move |(at, token)| {
        hash = hash.wrapping_mul(BASE).wrapping_add(*token);
        if at >= length {
            hash = hash.wrapping_sub(tokens[at - length].wrapping_mul(first));
        }
        (at + 1 >= length).then_some(hash)
    })
}

/// The detector keeps white space between tags as a token of its own, at most one in three, so its runs of a file
/// with markup can hold fewer of the tokens counted here.
pub fn run_length(file: &str, tokens: usize) -> usize {
    if file.ends_with("x") { tokens / 2 } else { tokens }
}

/// Hashes of shorter runs, of which equal runs of `length` tokens have the same one at the same place: the smallest
/// in every row of short runs that makes up a run of that length.
fn marks(tokens: &[u64], length: usize) -> Vec<u64> {
    let short = (length * SHORT.0 / SHORT.1).max(1);
    let window = length - short + 1;
    let hashes: Vec<u64> = runs(tokens, short).collect();
    let mut found = Vec::new();
    let mut last = None;
    for from in 0..(hashes.len() + 1).saturating_sub(window) {
        let end = from + window - 1;
        let least = match last {
            Some(least) if least >= from && hashes[end] >= hashes[least] => least,
            Some(least) if least >= from => end,
            _ => (from..=end).min_by_key(|at| hashes[*at]).expect("a window"),
        };
        if last != Some(least) {
            found.push(hashes[least]);
            last = Some(least);
        }
    }
    found
}

/// Whether each text may share a run of `length` tokens with another one or hold one twice. The detector takes a byte
/// order mark after the start for a token or for white space, so a text with one always counts.
pub fn sharing(texts: &[&str], length: usize) -> Vec<bool> {
    let length = length.max(1);
    let mut found: Vec<(u64, u32)> = texts
        .par_iter()
        .enumerate()
        .flat_map_iter(|(file, text)| {
            let mut read = Vec::new();
            tokens(text, &mut read);
            marks(&read, length).into_iter().map(move |hash| (hash, file as u32))
        })
        .collect();
    found.par_sort_unstable();
    let has_mark = |text: &&str| text.strip_prefix(MARK).unwrap_or(text).contains(MARK);
    let mut shares: Vec<bool> = texts.iter().map(has_mark).collect();
    for group in found
        .chunk_by(|left, right| left.0 == right.0)
        .filter(|group| group.len() > 1)
    {
        for (_, file) in group {
            shares[*file as usize] = true;
        }
    }
    shares
}

#[cfg(test)]
mod tests {
    use super::{runs, sharing, tokens};
    use std::collections::HashMap;

    #[test]
    fn a_text_shares_a_run_with_another_one_or_with_itself() {
        let texts = [
            "x = a+b;",
            "let y=a + b ;",
            "a+c;",
            "p q r s, p q r s",
            "é$_1",
            "é$_1 é$_",
        ];
        assert_eq!(sharing(&texts, 4), [true, true, false, true, false, false]);
        assert_eq!(sharing(&texts, 8), [false; 6]);
    }

    #[test]
    fn a_byte_order_mark_parts_no_run_and_keeps_its_text() {
        let texts = ["\u{feff}a b c", "a \u{feff}b c", "\u{feff}d e f", "g \u{feff}h"];
        assert_eq!(sharing(&texts, 3), [true, true, false, true]);
    }

    /// Texts over few words, so that runs repeat, overlap and tie.
    fn random_texts(state: &mut u64) -> Vec<String> {
        let mut next = |limit: u64| {
            *state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (*state >> 33) % limit
        };
        let words = 2 + next(4);
        let mut text = |_| {
            let length = 1 + next(30);
            (0..length).map(|_| format!("w{} ", next(words))).collect::<String>()
        };
        (0..4).map(&mut text).collect()
    }

    #[test]
    fn no_text_with_a_whole_shared_run_is_missed() {
        let mut state = 7;
        for round in 0..3000 {
            let texts = random_texts(&mut state);
            let length = 1 + round % 12;
            let mut holders: HashMap<u64, Vec<usize>> = HashMap::new();
            for (at, text) in texts.iter().enumerate() {
                let mut read = Vec::new();
                tokens(text, &mut read);
                runs(&read, length).for_each(|run| holders.entry(run).or_default().push(at));
            }
            let texts: Vec<&str> = texts.iter().map(String::as_str).collect();
            let shares = sharing(&texts, length);
            for at in holders.into_values().filter(|holders| holders.len() > 1).flatten() {
                assert!(shares[at], "{length} of {texts:?}");
            }
        }
    }
}
