mod members;
mod tokens;
mod units;

use super::facts::Stated;
use crate::engine::finding::Finding;
use std::collections::BTreeMap;

pub const RULE: &str = "repeated-hook-logic";

pub use units::read;

#[derive(Debug)]
pub struct Block {
    pub unit: String,
    pub names: Vec<String>,
    pub key: String,
    pub line: usize,
    pub column: usize,
}

fn listed(names: &[String]) -> String {
    names.iter().map(|name| format!("`{name}`")).collect::<Vec<_>>().join(", ")
}

pub fn findings(files: &[Stated]) -> Vec<Finding> {
    let mut copies: BTreeMap<(&str, &str), Vec<(&Stated, &Block)>> = BTreeMap::new();
    for stated in files.iter().filter(|stated| !stated.file.contains(".stories.")) {
        for block in &stated.blocks {
            copies.entry((stated.package.as_str(), block.key.as_str())).or_default().push((stated, block));
        }
    }
    let mut found = Vec::new();
    for mut same in copies.into_values() {
        same.sort_by_key(|(stated, block)| (&stated.file, block.line, block.column));
        let Some(((first, original), later)) = same.split_first() else { continue };
        for (stated, block) in later {
            let message = format!(
                "The state logic in {} of `{}` repeats `{}` ({}:{}). Move it into one custom hook and call it for both.",
                listed(&block.names),
                block.unit,
                original.unit,
                first.file,
                original.line
            );
            let subject = format!("{}: {}", block.unit, block.names.join(", "));
            found.push(super::finding(&stated.file, (block.line, block.column), RULE, subject, message));
        }
    }
    found
}
