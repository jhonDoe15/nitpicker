mod members;
mod tokens;
mod units;

use super::facts::Stated;
use crate::engine::finding::Finding;
use std::collections::{BTreeMap, HashMap};

pub const RULE: &str = "repeated-hook-logic";

pub use units::{names, read};

#[derive(Debug)]
pub struct Block {
    pub unit: String,
    pub names: Vec<String>,
    pub key: String,
    pub line: usize,
    pub column: usize,
    pub end_line: usize,
}

fn listed(names: &[String]) -> String {
    names
        .iter()
        .map(|name| format!("`{name}`"))
        .collect::<Vec<_>>()
        .join(", ")
}

type Copies<'s> = BTreeMap<(&'s str, &'s str), Vec<(&'s Stated, &'s Block)>>;

fn copies(files: &[Stated]) -> Copies<'_> {
    let mut copies = Copies::new();
    for stated in files.iter().filter(|stated| !stated.file.contains(".stories.")) {
        for block in &stated.blocks {
            copies
                .entry((stated.package.as_str(), block.key.as_str()))
                .or_default()
                .push((stated, block));
        }
    }
    copies
}

pub fn reported(files: &[Stated]) -> HashMap<&str, Vec<(usize, usize)>> {
    let mut spans: HashMap<&str, Vec<(usize, usize)>> = HashMap::new();
    for (stated, block) in copies(files).into_values().filter(|same| same.len() > 1).flatten() {
        spans
            .entry(stated.file.as_str())
            .or_default()
            .push((block.line, block.end_line));
    }
    spans
}

pub fn findings(files: &[Stated]) -> Vec<Finding> {
    let mut found = Vec::new();
    for mut same in copies(files).into_values() {
        same.sort_by_key(|(stated, block)| (&stated.file, block.line, block.column));
        let Some(((first, original), later)) = same.split_first() else {
            continue;
        };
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
            found.push(super::finding(
                &stated.file,
                (block.line, block.column),
                RULE,
                subject,
                message,
            ));
        }
    }
    found
}
