use crate::engine::report;
use serde_json::{Map, Value};
use std::collections::BTreeMap;

#[derive(Default)]
pub struct Findings(BTreeMap<(String, usize, usize), String>);

impl Findings {
    pub fn add(&mut self, file: &str, (line, column): (usize, usize), message: String) {
        self.0.entry((file.to_string(), line, column)).or_insert(message);
    }

    pub fn rows(self, command: &str) -> Vec<Value> {
        let rows = self.0.into_iter().map(|((file, line, column), message)| {
            report::finding(&file, command, (line, column), None, &message, Map::new())
        });
        rows.collect()
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Fix<'f> {
    CallOnHandle,
    CallOn(&'f str),
    Options,
    HandToExecute,
    MikroExecute,
}

fn harm(writes: bool) -> &'static str {
    match writes {
        true => "so its change stays when the transaction rolls back",
        false => "so it can miss what the transaction writes",
    }
}

fn around(handle: Option<&str>) -> String {
    handle.map_or_else(
        || "the transaction around it".to_string(),
        |handle| format!("the transaction `{handle}` around it"),
    )
}

pub struct Outside<'o> {
    pub name: &'o str,
    pub handle: Option<&'o str>,
    pub writes: bool,
    pub fix: Fix<'o>,
}

pub fn query(found: &Outside) -> String {
    let Outside {
        name,
        handle,
        writes,
        fix,
    } = *found;
    let head = format!("`{name}` does not run on {}, {}.", around(handle), harm(writes));
    let Some(handle) = handle else {
        let advice = match fix {
            Fix::Options => "pass it as `transaction` in its options",
            _ => "call it on that",
        };
        return format!("{head} Take the transaction as the parameter of the callback and {advice}.");
    };
    match fix {
        Fix::CallOnHandle => format!("{head} Call it on `{handle}`."),
        Fix::CallOn(target) => format!("{head} Call it on `{target}`."),
        Fix::Options => format!("{head} Pass `transaction: {handle}` in its options."),
        Fix::HandToExecute => format!("{head} Pass `{handle}` to its `execute`."),
        Fix::MikroExecute => format!("{head} Call `{handle}.execute` instead."),
    }
}

pub fn nested(name: &str, handle: Option<&str>) -> String {
    let outer = handle.map_or_else(
        || "the transaction".to_string(),
        |handle| format!("the transaction `{handle}`"),
    );
    let fix = handle.map_or_else(
        || "Take the transaction as the parameter of the callback and run its queries on that.".to_string(),
        |handle| format!("Run its queries on `{handle}`."),
    );
    format!(
        "`{name}` starts a transaction of its own inside {outer}, so its change stays when the outer one rolls back. \
         {fix}"
    )
}

pub struct Helper<'h> {
    pub name: &'h str,
    pub place: &'h str,
    pub writes: bool,
    pub takes_options: bool,
}

pub fn helper(found: &Helper, handle: Option<&str>) -> String {
    let Helper {
        name,
        place,
        writes,
        takes_options,
    } = *found;
    let around = around(handle);
    let head = match writes {
        true => format!(
            "`{name}` changes data outside {around} ({place}), so that change stays when the transaction rolls back."
        ),
        false => format!("`{name}` reads outside {around} ({place}), so it misses what the transaction has written."),
    };
    let what = if takes_options {
        "the transaction"
    } else {
        "the client to use"
    };
    match handle {
        Some(handle) => format!("{head} Let it take {what} and pass it `{handle}`."),
        None => format!(
            "{head} Take the transaction as the parameter of the callback, let `{name}` take {what} and pass it on."
        ),
    }
}
