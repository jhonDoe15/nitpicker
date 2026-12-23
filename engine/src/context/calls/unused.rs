//! `unused-result` (#5046): a function that builds a value none of its callers reads. Judged only when every caller
//! is known.
use super::Function;
use serde::Serialize;
use std::collections::HashSet;

#[derive(Debug, Serialize)]
pub struct Unused {
    pub file: String,
    pub line: usize,
    pub name: String,
    pub calls: usize,
    pub failure: Option<String>,
}

pub fn results(functions: &[Function], tests: &HashSet<&str>) -> Vec<Unused> {
    let dropped = |function: &&Function| {
        function.incomplete.is_none()
            && !function.calls.is_empty()
            && function.calls.iter().all(|call| call.uses.is_empty())
            && !tests.contains(function.file.as_str())
    };
    let judged = functions.iter().filter(dropped).filter_map(|function| {
        Some(Unused {
            file: function.file.clone(),
            line: function.line,
            name: function.name.clone(),
            calls: function.calls.len(),
            failure: function.result.as_ref()?.failure.clone(),
        })
    });
    judged.collect()
}
