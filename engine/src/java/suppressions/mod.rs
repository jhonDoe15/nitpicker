//! The annotations of a Java source that silence PMD, SpotBugs or Error Prone (`java-suppressions`). The engine
//! finds; `languages/java/adapters/suppressions/` words the findings. `docs/internals/engine/java.md` describes the
//! request and the rows.
mod found;
#[cfg(test)]
mod tests;
mod views;

use crate::cli::args::{self, Args};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::io::Write;

/// The first line of the request: what `@SuppressWarnings` may name.
#[derive(Deserialize)]
pub struct Names {
    /// The check names Error Prone accepts.
    pub suppressible: HashSet<String>,
    /// The PMD markers a method declaration may carry.
    pub accepted: HashSet<String>,
}

#[derive(Deserialize)]
struct Listed {
    path: String,
    display: String,
}

#[derive(Serialize)]
pub struct Suppression {
    tool: &'static str,
    line: usize,
    found: String,
    /// What makes the suppression the same one after the file changes.
    key: String,
}

#[derive(Serialize)]
struct Row<'a> {
    file: &'a str,
    #[serde(flatten)]
    suppression: Suppression,
}

fn read_line<T: for<'d> Deserialize<'d>>(line: &str) -> T {
    serde_json::from_str(line).unwrap_or_else(|problem| args::fail(&format!("java-suppressions: {problem} in {line}")))
}

/// `java-suppressions --in <file> [--out <file>]`: the first line of the input holds the Error Prone check names,
/// each other line a file.
pub fn run(rest: &[String]) {
    let mut arguments = Args::new("java-suppressions", rest);
    let (mut input, mut out) = (None, None);
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--in" => input = Some(arguments.value("--in")),
            "--out" => out = Some(arguments.value("--out")),
            other => arguments.unknown(other),
        }
    }
    let lines = args::lines(&arguments.required(input, "--in"));
    let Some((first, listed)) = lines.split_first() else {
        args::fail("java-suppressions: the input is empty")
    };
    let names: Names = read_line(first);
    let files: Vec<(Listed, Vec<Suppression>)> = listed
        .par_iter()
        .map(|line| {
            let listed: Listed = read_line(line);
            let bytes = args::read_bytes(&listed.path);
            let found = found::suppressions(&String::from_utf8_lossy(&bytes), &names);
            (listed, found)
        })
        .collect();
    let mut sink = args::sink(out.as_deref());
    crate::cli::typescript::write_header(&mut sink, "java-suppressions");
    for (listed, found) in files {
        for suppression in found {
            let row = Row {
                file: &listed.display,
                suppression,
            };
            serde_json::to_writer(&mut sink, &row)
                .map_err(std::io::Error::from)
                .and_then(|()| writeln!(sink))
                .unwrap_or_else(|problem| args::fail(&format!("cannot write: {problem}")));
        }
    }
}
