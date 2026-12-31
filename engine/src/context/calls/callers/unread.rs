//! `unread-result-field` (#5000): a field of the object a function returns that none of its callers reads.
use super::production;
use crate::context::calls::{Function, Use};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Debug, Deserialize, Serialize)]
pub struct Unread {
    pub file: String,
    pub line: usize,
    pub name: String,
    pub fields: Vec<String>,
    pub calls: usize,
    pub exported: bool,
}

/// The fields the callers read, or none when a caller does anything else with the object.
fn read<'f>(function: &'f Function, keys: &[String]) -> Option<HashSet<&'f str>> {
    let mut found = HashSet::new();
    for used in function.calls.iter().flat_map(|call| &call.uses) {
        match used {
            Use::Field { name } => {
                found.insert(name.as_str());
            }
            Use::Method { name, .. } if keys.contains(name) => {
                found.insert(name.as_str());
            }
            Use::Check { .. } => {}
            _ => return None,
        }
    }
    Some(found)
}

pub fn fields(functions: &[Function], tests: &HashSet<&str>) -> Vec<Unread> {
    let judged = functions.iter().filter_map(|function| {
        let calls = production(function, tests)?;
        let keys = function.result.as_ref()?.keys.as_ref()?;
        let read = read(function, keys)?;
        let fields: Vec<String> = keys
            .iter()
            .filter(|key| !read.contains(key.as_str()))
            .cloned()
            .collect();
        if calls.is_empty() || fields.is_empty() || !keys.iter().any(|key| read.contains(key.as_str())) {
            return None;
        }
        Some(Unread {
            file: function.file.clone(),
            line: function.line,
            name: function.name.clone(),
            fields,
            calls: calls.len(),
            exported: function.exported,
        })
    });
    judged.collect()
}
