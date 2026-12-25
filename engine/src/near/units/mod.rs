//! The near-duplicate units of every language: a name, a size and a language-neutral tree of the body. A tree-sitter
//! language describes its grammar in a `Grammar` table and gets its units from the one `Walker`; a language that is
//! not parsed with tree-sitter builds the same `Unit` its own way.
mod grammar;
#[cfg(test)]
mod tests;
mod tree;
mod walker;

pub use grammar::{Functions, Grammar, Kinds, Part, Shape, Value};
pub use tree::{SNIPPET_KINDS, SNIPPET_LENGTH, TreeNode, at, flat, is_space, none, short_text, valued};
pub use walker::{Hooks, Walker, units};

use serde::Serialize;
use std::collections::HashMap;

#[derive(Serialize, Debug)]
pub struct Unit {
    pub id: String,
    pub file: String,
    pub name: String,
    pub start: Option<u32>,
    pub end: Option<u32>,
    pub tokens: usize,
    #[serde(rename = "final")]
    pub is_final: bool,
    pub tree: TreeNode,
    /// Names whose value can differ between two reads, for the rules that decide conditions.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub changing: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub converts: Option<Conversion>,
}

#[derive(Serialize, Debug)]
pub struct Named {
    pub value: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub item: Option<String>,
}

#[derive(Serialize, Debug)]
pub struct Conversion {
    pub from: Named,
    pub to: Named,
    pub foreign: bool,
}

impl Unit {
    /// The unit of `tree`, called `name` in the file shown as `display`.
    pub fn of(display: &str, name: String, tokens: usize, is_final: bool, tree: TreeNode) -> Unit {
        Unit {
            id: format!("{display}#{name}"),
            file: display.to_string(),
            name,
            start: tree.start,
            end: tree.end,
            tokens,
            is_final,
            tree,
            changing: Vec::new(),
            converts: None,
        }
    }
}

/// Gives each label of a file its unit name: a label that comes again gets `#2`, `#3`...
#[derive(Default)]
pub struct UnitNames {
    seen: HashMap<String, usize>,
}

impl UnitNames {
    pub fn next(&mut self, label: String) -> String {
        let count = self.seen.entry(label.clone()).or_insert(0);
        *count += 1;
        if *count == 1 { label } else { format!("{label}#{count}") }
    }
}

/// Counts what the analyzer's token pattern matches: words, strings between two of the same `quotes` on one logical
/// run, and any other character that is not white space. A quote with no closing quote is a token of its own.
pub fn token_count(text: &str, quotes: &[char]) -> usize {
    let characters: Vec<char> = text.chars().collect();
    let word = |character: char| character.is_ascii_alphanumeric() || character == '_' || character == '$';
    let (mut count, mut index) = (0, 0);
    while index < characters.len() {
        let character = characters[index];
        if word(character) {
            while index < characters.len() && word(characters[index]) {
                index += 1;
            }
        } else if quotes.contains(&character) {
            let mut end = index + 1;
            let closed = loop {
                match characters.get(end) {
                    None => break false,
                    Some('\\') => match characters.get(end + 1) {
                        Some('\n' | '\r' | '\u{2028}' | '\u{2029}') | None => break false,
                        Some(_) => end += 2,
                    },
                    Some(found) if *found == character => break true,
                    Some(_) => end += 1,
                }
            };
            index = if closed { end + 1 } else { index + 1 };
        } else {
            index += 1;
            if is_space(character) {
                continue;
            }
        }
        count += 1;
    }
    count
}
