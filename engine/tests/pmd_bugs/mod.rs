//! What PMD should have reported for a fixture, from two more files of rows: what it gets wrong and what it misses.
use crate::pmd_rows::{Fixture, Row};

/// The rows PMD reported with its own mistakes taken out and what it misses added.
pub fn corrected(fixture: &Fixture, name: &str) -> Vec<Row> {
    let (mut right, wrong) = (fixture.expected(name), fixture.expected(&format!("{name}-pmd-wrong")));
    let before = right.len();
    right.retain(|row| !wrong.contains(row));
    assert_eq!(before - right.len(), wrong.len());
    right.extend(fixture.expected(&format!("{name}-pmd-missed")));
    right.sort();
    right
}
