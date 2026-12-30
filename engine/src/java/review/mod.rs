//! The source rules of Java and Kotlin that read tokens and need no build (`java-review`). The engine finds; the
//! TypeScript side in `languages/java/adapters/review-rules/` words the messages. `docs/internals/engine/java.md`
//! describes the request and the rows.
mod copied_tests;
mod fixed_delays;
mod max_values;
mod null_branches;
mod source;
#[cfg(test)]
mod tests;
mod value_checks;

use crate::cli::args::{self, Args};
use crate::java::tokens;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use source::Source;
use std::io::Write;

/// The rules by their names in reports.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub enum Check {
    CopyPastedTest,
    MaxValueOverflow,
    UninjectableDelay,
    NullBranchFallThrough,
    UncheckedResponseBody,
    NanOnlyGuard,
    NegativeCountArgument,
    IndexBoundOffByOne,
    BackoffShiftOverflow,
    WallClockElapsed,
}

#[derive(Deserialize)]
struct Request {
    checks: Vec<Check>,
}

#[derive(Deserialize)]
struct Listed {
    path: String,
    display: String,
    #[serde(default)]
    test: bool,
}

impl Listed {
    fn is_kotlin(&self) -> bool {
        self.path.ends_with(".kt")
    }
}

/// A production file, read for the rules that look at the methods of a file.
pub struct Main<'a> {
    pub display: &'a str,
    pub source: Source<'a>,
}

#[derive(Serialize)]
pub struct Row {
    file: String,
    line: u32,
    /// What the message of the rule is made of.
    data: Value,
}

fn row(file: &str, line: u32, data: Value) -> Row {
    Row {
        file: file.to_string(),
        line,
        data,
    }
}

type Rows = Vec<(Check, Row)>;

fn file_rows(main: &Main, wanted: &[Check]) -> Rows {
    let mut rows = value_checks::rows(main.display, &main.source, wanted);
    if wanted.contains(&Check::UninjectableDelay) {
        let found = fixed_delays::rows(main.display, &main.source);
        rows.extend(found.into_iter().map(|row| (Check::UninjectableDelay, row)));
    }
    if wanted.contains(&Check::NullBranchFallThrough) {
        let found = null_branches::rows(main.display, &main.source);
        rows.extend(found.into_iter().map(|row| (Check::NullBranchFallThrough, row)));
    }
    rows
}

/// The rows of all wanted rules, those of one rule in the order the files are listed.
fn review(files: &[(Listed, String)], wanted: &[Check]) -> Rows {
    let main: Vec<Main> = files
        .par_iter()
        .filter(|(listed, _)| !listed.test && wanted.iter().any(|check| *check != Check::CopyPastedTest))
        .map(|(listed, text)| Main {
            display: &listed.display,
            source: Source::read(text, listed.is_kotlin()),
        })
        .collect();
    let mut rows: Rows = main.par_iter().flat_map_iter(|main| file_rows(main, wanted)).collect();
    if wanted.contains(&Check::MaxValueOverflow) {
        rows.extend(
            max_values::rows(&main)
                .into_iter()
                .map(|row| (Check::MaxValueOverflow, row)),
        );
    }
    if wanted.contains(&Check::CopyPastedTest) {
        rows.par_extend(
            files
                .par_iter()
                .filter(|(listed, _)| listed.test)
                .flat_map_iter(|(listed, text)| {
                    let tokens = tokens::tokenize(text, listed.is_kotlin());
                    copied_tests::rows(&listed.display, &tokens, listed.is_kotlin())
                })
                .map(|row| (Check::CopyPastedTest, row)),
        );
    }
    rows
}

fn read_line<T: for<'d> Deserialize<'d>>(line: &str) -> T {
    serde_json::from_str(line).unwrap_or_else(|problem| args::fail(&format!("java-review: {problem} in {line}")))
}

/// `java-review --in <file> [--out <file>]`: the first line of the input names the rules, each other line a file.
pub fn run(rest: &[String]) {
    let mut arguments = Args::new("java-review", rest);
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
        args::fail("java-review: the input is empty")
    };
    let Request { checks } = read_line(first);
    let files: Vec<(Listed, String)> = listed
        .par_iter()
        .map(|line| {
            let listed: Listed = read_line(line);
            let bytes = args::read_bytes(&listed.path);
            let text = String::from_utf8_lossy(&bytes).into_owned();
            (listed, text)
        })
        .collect();
    let rows = review(&files, &checks);
    let mut sink = args::sink(out.as_deref());
    crate::cli::typescript::write_header(&mut sink, "java-review");
    for (check, row) in rows {
        let line = serde_json::json!({ "rule": check, "file": row.file, "line": row.line, "data": row.data });
        writeln!(sink, "{line}").unwrap_or_else(|problem| args::fail(&format!("cannot write: {problem}")));
    }
}
