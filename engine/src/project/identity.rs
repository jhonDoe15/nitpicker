//! The parts identities are made of, as `shared/rules/finding-parts.mts` makes them. A finding keeps its identity
//! between two runs only when every part comes out the same.
use super::js_trim;
use crate::typescript::unicode::{is_letter, is_letter_or_number};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::fmt::Write;

const HASH_BYTES: usize = 12;
const PLACEHOLDER: char = '\0';

pub fn hash(text: &str) -> String {
    let mut shown = String::with_capacity(2 * HASH_BYTES);
    for byte in Sha256::digest(text).iter().take(HASH_BYTES) {
        write!(shown, "{byte:02x}").expect("text");
    }
    shown
}

fn is_name_character(character: char) -> bool {
    is_letter_or_number(character) || character == '_' || character == '$'
}

/// The runs of name characters in the text and what is between them.
fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split_inclusive(|character| !is_name_character(character))
        .flat_map(|part| {
            let end = part.trim_end_matches(|character| !is_name_character(character)).len();
            let (word, rest) = part.split_at(end);
            [word, rest]
        })
        .filter(|part| !part.is_empty())
}

fn starts_name(character: char) -> bool {
    is_letter(character) || character == '_' || character == '$'
}

/// The hash of the text with every part of the name left out, so that a renamed declaration keeps it.
pub fn name_free_hash(text: &str, name: &str) -> String {
    let parts: HashSet<&str> = words(name)
        .map(|word| word.trim_start_matches(|character| !starts_name(character)))
        .filter(|part| !part.is_empty())
        .collect();
    let mut masked = String::with_capacity(text.len());
    for word in words(text) {
        if parts.contains(word) {
            masked.push(PLACEHOLDER);
        } else {
            masked.push_str(word);
        }
    }
    hash(&masked)
}

/// The first line of a declaration that is neither empty nor a decorator.
pub fn declaration_line(text: &str) -> &str {
    text.split('\n')
        .map(js_trim)
        .find(|line| !line.is_empty() && !line.starts_with('@'))
        .unwrap_or_default()
}

/// Counts how often each key came up, from 1.
#[derive(Default)]
pub struct Occurrences(HashMap<String, usize>);

impl Occurrences {
    pub fn next(&mut self, key: &str) -> usize {
        let count = self.0.entry(key.to_string()).or_default();
        *count += 1;
        *count
    }
}
