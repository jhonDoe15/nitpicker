//! `unused-result` (#5046): a function that builds a value none of its callers reads. Judged only when every caller
//! is known.
use super::Function;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Debug, Deserialize, Serialize)]
pub struct Unused {
    pub file: String,
    pub line: usize,
    pub name: String,
    pub calls: usize,
    pub failure: Option<String>,
    pub exported: bool,
}

/// A function that neither is `async` nor says what it returns, and that a caller waits for, may hand back a promise
/// the caller needs.
fn held_promise(function: &Function) -> bool {
    !function.asynchronous && function.return_type.is_none() && function.calls.iter().any(|call| call.awaited)
}

pub fn results(functions: &[Function], tests: &HashSet<&str>) -> Vec<Unused> {
    let dropped = |function: &&Function| {
        function.incomplete.is_none()
            && !function.calls.is_empty()
            && function.calls.iter().all(|call| call.uses.is_empty())
            && !tests.contains(function.file.as_str())
            && !held_promise(function)
    };
    let judged = functions.iter().filter(dropped).filter_map(|function| {
        Some(Unused {
            file: function.file.clone(),
            line: function.line,
            name: function.name.clone(),
            calls: function.calls.len(),
            exported: function.exported,
            failure: function.result.as_ref()?.failure.clone(),
        })
    });
    judged.collect()
}
