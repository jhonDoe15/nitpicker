//! The rules about text put together by string calls: `PatternTranslation`, `ExpandingReplacement` and
//! `UnescapedHtmlValue`.
mod markup;
mod names;
mod replacements;
mod translations;

use super::source::Source;
use super::{Check, Row};

/// The rows of the wanted rules, one rule after the other.
pub fn rows(display: &str, source: &Source, wanted: &[Check]) -> Vec<(Check, Row)> {
    type Find = fn(&str, &Source) -> Vec<Row>;
    let finders: [(Check, Find); 3] = [
        (Check::PatternTranslation, translations::rows),
        (Check::ExpandingReplacement, replacements::rows),
        (Check::UnescapedHtmlValue, markup::rows),
    ];
    finders
        .into_iter()
        .filter(|(check, _)| wanted.contains(check))
        .flat_map(|(check, find)| find(display, source).into_iter().map(move |row| (check, row)))
        .collect()
}
