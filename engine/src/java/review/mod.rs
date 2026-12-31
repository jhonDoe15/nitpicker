//! The source rules of Java and Kotlin that read tokens and need no build (`java-review`). The engine finds; the
//! TypeScript side in `languages/java/adapters/review-rules/` words the messages. `docs/internals/engine/java.md`
//! describes the request and the rows.
mod call_texts;
mod copied_constants;
mod copied_tests;
mod fixed_delays;
mod max_values;
mod null_branches;
mod nullable_returns;
mod self_recursion;
mod source;
mod string_calls;
#[cfg(test)]
mod tests;
mod value_checks;

use crate::cli::args::{self, Args};
use crate::java::tokens;
use rayon::prelude::*;
use rustc_hash::{FxHashMap, FxHashSet};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use source::Source;
use std::io::Write;
use std::sync::Arc;

/// The rules by their names in reports.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub enum Check {
    CopiedConstantInTest,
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
    SelfRecursion,
    PatternTranslation,
    ExpandingReplacement,
    UnescapedHtmlValue,
    NullableReturnUse,
    AffixWithoutBoundary,
    AffixRemovedByReplace,
    CaseMismatchedLookup,
    PreconditionMessageNamesOtherValue,
    MalformedQueryText,
    UnpagedListing,
}

#[derive(Deserialize)]
struct Request {
    checks: Vec<Check>,
}

/// The rules a file is listed for. Copied constants skip other folders than the rest, so they list their own files.
#[derive(Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
enum Part {
    Main,
    Test,
    Constants,
    ConstantTests,
}

#[derive(Deserialize)]
struct Listed {
    path: String,
    display: String,
    part: Part,
}

impl Listed {
    fn is_kotlin(&self) -> bool {
        self.path.ends_with(".kt")
    }
}

/// A production file, read for the rules that look at the methods of a file.
pub struct Main<'a> {
    pub display: &'a str,
    pub text: &'a str,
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
    rows.extend(call_texts::rows(main.display, &main.source, wanted));
    rows.extend(string_calls::rows(main.display, &main.source, wanted));
    if wanted.contains(&Check::SelfRecursion) {
        let found = self_recursion::rows(main.display, &main.source);
        rows.extend(found.into_iter().map(|row| (Check::SelfRecursion, row)));
    }
    if wanted.contains(&Check::NullBranchFallThrough) {
        let found = null_branches::rows(main.display, &main.source);
        rows.extend(found.into_iter().map(|row| (Check::NullBranchFallThrough, row)));
    }
    rows
}

/// The rows of all wanted rules, those of one rule in the order the files are listed.
fn review(files: &[(Listed, Arc<str>)], wanted: &[Check]) -> Rows {
    let main: Vec<Main> = files
        .par_iter()
        .filter(|(listed, _)| listed.part == Part::Main)
        .map(|(listed, text)| Main {
            display: &listed.display,
            text,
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
    if wanted.contains(&Check::NullableReturnUse) {
        rows.extend(
            nullable_returns::rows(&main)
                .into_iter()
                .map(|row| (Check::NullableReturnUse, row)),
        );
    }
    if wanted.contains(&Check::CopyPastedTest) {
        rows.par_extend(
            files
                .par_iter()
                .filter(|(listed, _)| listed.part == Part::Test)
                .flat_map_iter(|(listed, text)| {
                    let tokens = tokens::tokenize(text, listed.is_kotlin());
                    copied_tests::rows(&listed.display, &tokens, listed.is_kotlin())
                })
                .map(|row| (Check::CopyPastedTest, row)),
        );
    }
    if wanted.contains(&Check::CopiedConstantInTest) {
        let found = copied_constants::rows(&texts_of(files, Part::Constants), &texts_of(files, Part::ConstantTests));
        rows.extend(found.into_iter().map(|row| (Check::CopiedConstantInTest, row)));
    }
    rows
}

fn texts_of(files: &[(Listed, Arc<str>)], part: Part) -> Vec<copied_constants::Text<'_>> {
    let listed = files.iter().filter(|(listed, _)| listed.part == part);
    listed
        .map(|(listed, text)| copied_constants::Text {
            display: &listed.display,
            text,
            kotlin: listed.is_kotlin(),
        })
        .collect()
}

/// The text of each listed file, read once however many parts list it.
fn read_texts(listed: Vec<Listed>) -> Vec<(Listed, Arc<str>)> {
    let paths: FxHashSet<&str> = listed.iter().map(|listed| listed.path.as_str()).collect();
    let texts: FxHashMap<String, Arc<str>> = paths
        .into_par_iter()
        .map(|path| {
            (
                path.to_string(),
                Arc::from(String::from_utf8_lossy(&args::read_bytes(path))),
            )
        })
        .collect();
    listed
        .into_iter()
        .map(|listed| {
            let text = Arc::clone(&texts[&listed.path]);
            (listed, text)
        })
        .collect()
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
    let files = read_texts(listed.par_iter().map(|line| read_line(line)).collect());
    let rows = review(&files, &checks);
    let mut sink = args::sink(out.as_deref());
    crate::cli::typescript::write_header(&mut sink, "java-review");
    for (check, row) in rows {
        let line = serde_json::json!({ "rule": check, "file": row.file, "line": row.line, "data": row.data });
        writeln!(sink, "{line}").unwrap_or_else(|problem| args::fail(&format!("cannot write: {problem}")));
    }
}
