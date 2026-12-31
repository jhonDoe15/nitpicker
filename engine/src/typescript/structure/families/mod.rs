//! Rules over the top-level definitions of all modules at once: modules that repeat the same parts, and tables that
//! lack a key other modules have.
mod bodies;
mod buckets;
mod groups;
mod key_tables;
mod parallel;
mod repeated_tables;
#[cfg(test)]
mod tests;
mod words;

use crate::project::facts::Source;
use crate::project::rows::Row;

#[derive(Debug, PartialEq, Eq)]
pub struct Found {
    pub rule: &'static str,
    pub path: String,
    pub identity: String,
    pub symbol: Option<String>,
    pub line: usize,
    pub message: String,
}

impl From<Found> for Row {
    fn from(found: Found) -> Row {
        let row = Row::enforceable(found.rule, found.path, found.identity, found.message).line(found.line);
        match found.symbol {
            Some(symbol) => row.symbol(symbol),
            None => row,
        }
    }
}

const LISTED: usize = 3;

fn listed_up_to(items: &[&str]) -> String {
    let listed = items[..items.len().min(LISTED)].join(", ");
    match items.len().saturating_sub(LISTED) {
        0 => listed,
        rest => format!("{listed} and {rest} more"),
    }
}

/// The findings of both rules for the production modules of a project.
pub fn findings(modules: &[Source]) -> Vec<Found> {
    let (mut found, tables) = rayon::join(|| parallel::findings(modules), || repeated_tables::findings(modules));
    found.extend(tables);
    found
}
