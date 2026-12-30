//! Unicode properties as Node's `RegExp` answers `\p{...}`. The `regex` crate's tables can be older than Node's,
//! so `properties.tsv` lists, for each property that differs, the code points where the answers differ (`flip`),
//! or the whole set where the crate does not know the property (`whole`), and the spellings Node accepts for it.
//! `parity/unicode-properties-expected.mts` writes Node's sets; the ignored test `write_properties` turns them
//! into `properties.tsv`.
use regex::Regex;
use std::collections::HashMap;
use std::sync::{LazyLock, OnceLock};

#[cfg(test)]
mod tests;

struct Overlay {
    whole: bool,
    ranges: Vec<(u32, u32)>,
}

struct Table {
    spellings: HashMap<&'static str, &'static str>,
    overlays: HashMap<&'static str, Overlay>,
}

fn ranges(text: &str) -> Vec<(u32, u32)> {
    let bound = |hex: &str| u32::from_str_radix(hex, 16).expect("hex code point");
    let range = |run: &str| run.split_once('-').map(|(low, high)| (bound(low), bound(high)));
    text.split(',').filter_map(range).collect()
}

fn table() -> &'static Table {
    static TABLE: OnceLock<Table> = OnceLock::new();
    TABLE.get_or_init(|| {
        let mut table = Table {
            spellings: HashMap::new(),
            overlays: HashMap::new(),
        };
        for line in include_str!("properties.tsv").lines() {
            let fields: Vec<&'static str> = line.split('\t').collect();
            match fields.as_slice() {
                ["=", spelling, key] => {
                    table.spellings.insert(spelling, key);
                }
                [key, kind, runs] => {
                    table.overlays.insert(
                        key,
                        Overlay {
                            whole: *kind == "whole",
                            ranges: ranges(runs),
                        },
                    );
                }
                _ => {}
            }
        }
        table
    })
}

/// One `\p{...}` property: the `regex` crate's set, with the code points where Node answers otherwise flipped.
pub struct Property {
    pattern: Option<Regex>,
    flips: &'static [(u32, u32)],
}

impl Property {
    /// The property a `\p{...}` spelling names, or `None` when neither Node's tables here nor the crate know it.
    pub fn named(spelling: &str) -> Option<Property> {
        let table = table();
        let key = table.spellings.get(spelling).copied().unwrap_or(spelling);
        let overlay = table.overlays.get(key);
        let flips = overlay.map_or_default(|overlay| overlay.ranges.as_slice());
        if overlay.is_some_and(|overlay| overlay.whole) {
            return Some(Property { pattern: None, flips });
        }
        let pattern = Regex::new(&format!(r"^\p{{{key}}}$")).ok()?;
        Some(Property {
            pattern: Some(pattern),
            flips,
        })
    }

    pub fn contains(&self, character: char) -> bool {
        let code = character as u32;
        let base = self
            .pattern
            .as_ref()
            .is_some_and(|pattern| pattern.is_match(character.encode_utf8(&mut [0; 4])));
        let flipped = self.flips.binary_search_by(|&(low, high)| {
            if high < code {
                std::cmp::Ordering::Less
            } else if low > code {
                std::cmp::Ordering::Greater
            } else {
                std::cmp::Ordering::Equal
            }
        });
        base != flipped.is_ok()
    }
}

/// `\p{L}`: a letter.
pub fn is_letter(character: char) -> bool {
    static LETTER: LazyLock<Property> = LazyLock::new(|| Property::named("L").expect("letter property"));
    character.is_ascii_alphabetic() || (!character.is_ascii() && LETTER.contains(character))
}

/// `[\p{L}\p{N}]`: a letter or a number.
pub fn is_letter_or_number(character: char) -> bool {
    static NUMBER: LazyLock<Property> = LazyLock::new(|| Property::named("N").expect("number property"));
    character.is_ascii_digit() || is_letter(character) || (!character.is_ascii() && NUMBER.contains(character))
}
