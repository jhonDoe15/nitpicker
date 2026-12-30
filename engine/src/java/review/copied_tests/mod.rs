//! `CopyPastedTest`: test methods of one class, and Kotest tests of one block, that differ only in their literals.
mod bodies;
mod layout;
#[cfg(test)]
mod tests;

use super::{Row, row};
use crate::java::tokens::Token;
use bodies::TestBody;
use rustc_hash::FxHashMap;
use serde_json::json;

const MIN_COPIES: usize = 3;

pub fn rows(display: &str, tokens: &[Token], kotlin: bool) -> Vec<Row> {
    let tests = bodies::read(tokens, kotlin);
    let mut groups: Vec<Vec<&TestBody>> = Vec::new();
    let mut known: FxHashMap<(Option<usize>, &str), usize> = FxHashMap::default();
    for test in &tests {
        let group = *known.entry((test.parent, &test.shape)).or_insert_with(|| {
            groups.push(Vec::new());
            groups.len() - 1
        });
        groups[group].push(test);
    }
    groups
        .iter()
        .flat_map(|group| {
            group.iter().skip(MIN_COPIES - 1).map(|test| {
                row(
                    display,
                    test.line,
                    json!({ "name": test.name, "count": group.len() - 1 }),
                )
            })
        })
        .collect()
}
