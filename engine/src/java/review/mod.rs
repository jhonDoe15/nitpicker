//! The source rules of Java and Kotlin that read tokens and need no build (`java-review`). The engine finds; the
//! TypeScript side in `languages/java/adapters/review-rules/` words the messages. `docs/internals/engine/java.md`
//! describes the request and the rows.
mod call_texts;
mod copied_constants;
mod copied_tests;
mod delegate_defaults;
mod fixed_delays;
mod hidden_fields;
mod max_values;
mod mutating_methods;
mod null_branches;
mod nullable_returns;
mod round_trips;
mod self_recursion;
mod source;
mod spring_contexts;
mod string_calls;
#[cfg(test)]
mod tests;
mod types;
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
    UntestedRoundTrip,
    SpringContextPerMockSet,
    MutatingMethodInDomain,
    DelegateSkipsDefaultMethod,
    HiddenInheritedField,
}

#[derive(Deserialize)]
struct Request {
    checks: Vec<Check>,
}

/// The rules a file is listed for. Rules that read tests skip other folders than each other, so they list their own.
#[derive(Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
enum Part {
    Main,
    Test,
    Constants,
    ConstantTests,
    RoundTripTests,
    ContextTests,
}

#[derive(Deserialize)]
struct Listed {
    path: String,
    display: String,
    part: Part,
    /// The module of the build that a test of `context-tests` belongs to.
    #[serde(default)]
    module: usize,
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
    if wanted.contains(&Check::MutatingMethodInDomain) {
        let found = mutating_methods::rows(main);
        rows.extend(found.into_iter().map(|row| (Check::MutatingMethodInDomain, row)));
    }
    if wanted.contains(&Check::NullBranchFallThrough) {
        let found = null_branches::rows(main.display, &main.source);
        rows.extend(found.into_iter().map(|row| (Check::NullBranchFallThrough, row)));
    }
    rows
}

/// The rows of all wanted rules, those of one rule in the order the files are listed.
fn review(files: &[File], wanted: &[Check]) -> Rows {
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
    let mut add = |check: Check, find: &dyn Fn() -> Vec<Row>| {
        if wanted.contains(&check) {
            rows.extend(find().into_iter().map(|row| (check, row)));
        }
    };
    add(Check::MaxValueOverflow, &|| max_values::rows(&main));
    add(Check::NullableReturnUse, &|| nullable_returns::rows(&main));
    add(Check::UntestedRoundTrip, &|| {
        let tests: Vec<&str> = part_of(files, Part::RoundTripTests).map(|(_, text)| &**text).collect();
        round_trips::rows(&main, &tests)
    });
    if wanted.contains(&Check::DelegateSkipsDefaultMethod) || wanted.contains(&Check::HiddenInheritedField) {
        let types = types::declared(&main);
        let index = types::Index::new(&types);
        add(Check::DelegateSkipsDefaultMethod, &|| {
            delegate_defaults::rows(&main, &index)
        });
        add(Check::HiddenInheritedField, &|| hidden_fields::rows(&main, &index));
    }
    add(Check::SpringContextPerMockSet, &|| {
        let tests = part_of(files, Part::ContextTests).map(|(listed, text)| spring_contexts::Test {
            display: &listed.display,
            text,
            module: listed.module,
        });
        spring_contexts::rows(&tests.collect::<Vec<_>>())
    });
    add(Check::CopiedConstantInTest, &|| {
        copied_constants::rows(&texts_of(files, Part::Constants), &texts_of(files, Part::ConstantTests))
    });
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
    rows
}

type File = (Listed, Arc<str>);

fn part_of(files: &[File], part: Part) -> impl Iterator<Item = &File> {
    files.iter().filter(move |(listed, _)| listed.part == part)
}

fn texts_of(files: &[File], part: Part) -> Vec<copied_constants::Text<'_>> {
    part_of(files, part)
        .map(|(listed, text)| copied_constants::Text {
            display: &listed.display,
            text,
            kotlin: listed.is_kotlin(),
        })
        .collect()
}

/// The text of each listed file, read once however many parts list it.
fn read_texts(listed: Vec<Listed>) -> Vec<File> {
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
