//! The rules about the texts and collections that calls are given.
mod affixes;
mod calls;
mod case_lookups;
mod listings;
mod preconditions;
mod queries;
#[cfg(test)]
mod tests;
mod words;

use super::source::Source;
use super::{Check, Row};
use calls::{Call, calls_of};

/// The rows of the wanted rules, one rule after the other.
pub fn rows(display: &str, source: &Source, wanted: &[Check]) -> Vec<(Check, Row)> {
    type Find = fn(&str, &Source, &[Call]) -> Vec<Row>;
    let finders: [(Check, Find); 6] = [
        (Check::AffixWithoutBoundary, affixes::rows),
        (Check::AffixRemovedByReplace, affixes::replaces::rows),
        (Check::CaseMismatchedLookup, case_lookups::rows),
        (Check::PreconditionMessageNamesOtherValue, preconditions::rows),
        (Check::MalformedQueryText, |display, source, _| {
            queries::rows(display, source)
        }),
        (Check::UnpagedListing, listings::rows),
    ];
    if !finders.iter().any(|(check, _)| wanted.contains(check)) {
        return Vec::new();
    }
    let calls = calls_of(source);
    finders
        .into_iter()
        .filter(|(check, _)| wanted.contains(check))
        .flat_map(|(check, find)| {
            let rows = find(display, source, &calls);
            rows.into_iter().map(move |row| (check, row))
        })
        .collect()
}
