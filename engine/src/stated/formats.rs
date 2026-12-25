use super::facts::{Family, Format, Stated};
use crate::engine::finding::Finding;
use std::collections::BTreeMap;

pub const RULE: &str = "repeated-format";
const MINIMUM_LENGTH: usize = 12;
const MINIMUM_STATED: usize = 4;

fn stated_characters(pattern: &str) -> usize {
    let mut characters = pattern.chars().peekable();
    let mut count = 0;
    while let Some(character) = characters.next() {
        match character {
            '\\' => {
                let escaped = characters.next();
                if escaped.is_some_and(|escaped| !"sSdDwWbBnrtfv0".contains(escaped)) {
                    count += 1;
                }
                if matches!(escaped, Some('p' | 'P')) {
                    characters.by_ref().take_while(|inside| *inside != '}').for_each(drop);
                }
            }
            '{' => characters.by_ref().take_while(|inside| *inside != '}').for_each(drop),
            '^' | '$' | '*' | '+' | '?' | '|' | '(' | ')' | '[' | ']' | '.' | ':' | ' ' | '-' | '}' => {}
            _ => count += 1,
        }
    }
    count
}

fn is_one_word(pattern: &str) -> bool {
    let inside = pattern.strip_prefix('^').unwrap_or(pattern);
    let inside = inside.strip_prefix("\\b").unwrap_or(inside);
    let inside = inside.strip_suffix('$').unwrap_or(inside);
    let inside = inside.strip_suffix("\\b").unwrap_or(inside);
    inside
        .chars()
        .all(|character| character.is_alphanumeric() || " _-".contains(character))
}

fn states_a_format(format: &Format) -> bool {
    let pattern = &format.pattern;
    pattern.chars().count() >= MINIMUM_LENGTH && stated_characters(pattern) >= MINIMUM_STATED && !is_one_word(pattern)
}

fn others(files: &[&str], own: &str) -> String {
    let named: Vec<&str> = files.iter().copied().filter(|file| *file != own).collect();
    match named.len() {
        0..=3 => named.join(", "),
        more => format!("{} and {} more", named[..3].join(", "), more - 3),
    }
}

pub fn findings(files: &[Stated]) -> Vec<Finding> {
    let mut groups: BTreeMap<(Family, &str, &str, &str), BTreeMap<&str, &Format>> = BTreeMap::new();
    for stated in files {
        for format in stated.formats.iter().filter(|format| states_a_format(format)) {
            let key = (
                stated.family,
                stated.package.as_str(),
                format.pattern.as_str(),
                format.flags.as_str(),
            );
            let copy = groups
                .entry(key)
                .or_default()
                .entry(stated.file.as_str())
                .or_insert(format);
            if (format.line, format.column) < (copy.line, copy.column) {
                *copy = format;
            }
        }
    }
    let mut found = Vec::new();
    for copies in groups.values().filter(|copies| copies.len() >= 2) {
        let names: Vec<&str> = copies.keys().copied().collect();
        for (file, format) in copies {
            let message = format!(
                "The regex `{}` is also written in {}. Define it once and use that definition everywhere.",
                format.pattern,
                others(&names, file)
            );
            let subject = format!("/{}/{}", format.pattern, format.flags);
            found.push(super::finding(
                file,
                (format.line, format.column),
                RULE,
                subject,
                message,
            ));
        }
    }
    found
}
