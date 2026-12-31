//! The report of functions that another command has read.
use super::{Unit, line, reported};
use crate::near::findings::{RawUnit, found_in, unique_ids};
use crate::near::tree::Tree;
use std::collections::HashSet;

/// The report lines of functions another command has read: none a conversion, exact copies left out.
pub(crate) fn report_of(functions: Vec<Read>, excepted: &HashSet<String>) -> Vec<String> {
    let mut raw: Vec<RawUnit> = functions
        .iter()
        .map(|function| RawUnit {
            id: format!("{}#{}", function.file, function.name),
            file: function.file.clone(),
            name: function.name.clone(),
            is_final: function.is_final,
        })
        .collect();
    unique_ids(&mut raw);
    let trees: Vec<Tree> = functions.iter().map(|function| function.tree.clone()).collect();
    let findings = found_in(&raw, &trees);
    let units: Vec<Unit> = functions
        .into_iter()
        .zip(raw)
        .map(|(function, raw)| Unit {
            id: raw.id,
            excepted: excepted.contains(&function.file),
            file: function.file,
            name: function.name,
            start: function.start,
            end: function.end,
            tokens: function.tokens,
            test: function.is_test,
            converts: None,
            tree: function.tree,
        })
        .collect();
    reported(&units, findings, false).iter().map(line).collect()
}

/// A function as another command has read it.
#[derive(Clone)]
pub(crate) struct Read {
    pub(crate) file: String,
    pub(crate) name: String,
    pub(crate) start: i64,
    pub(crate) end: i64,
    pub(crate) tokens: i64,
    pub(crate) is_final: bool,
    pub(crate) is_test: bool,
    pub(crate) tree: Tree,
}
