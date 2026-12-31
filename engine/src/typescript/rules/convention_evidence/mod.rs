//! `typescript-convention-evidence --requests <file> [--out <file>]`: what each file says about the conventions of the
//! project that takes a syntax tree to see. The file holds one JSON line per source file, `{file, text, measures}`,
//! because the texts of a base revision are in no folder. The answer has one JSON line per request, in order: an
//! object with the evidence of each measure asked for. A file that does not parse gives none.
mod assertions;
mod jsx;
mod table_reads;
#[cfg(test)]
mod tests;

use super::support::view::View;
use crate::cli::args::{self, Args};
use crate::typescript::{ParsedFile, with_parsed};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

const COMMAND: &str = "typescript-convention-evidence";
const MIN_SITES: usize = 3;
const PADDED_SHARE: f64 = 0.9;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
enum Measure {
    AssertionHelpers,
    BlankLines,
    JsxBrackets,
    JsxQuotes,
    RouteAuth,
    TableReads,
}

#[derive(Deserialize)]
struct Request {
    file: String,
    text: String,
    measures: Vec<Measure>,
}

fn blank_lines(file: &ParsedFile, view: &View) -> Vec<String> {
    let sites = super::spacing::blank_boundaries(file, view);
    if sites.len() < MIN_SITES {
        return Vec::new();
    }
    let padded = sites.iter().filter(|blank| **blank).count();
    let is_padded = padded as f64 >= sites.len() as f64 * PADDED_SHARE;
    vec![if is_padded { "padded" } else { "compact" }.to_string()]
}

fn evidence(request: &Request) -> HashMap<Measure, Vec<String>> {
    let text = request.text.strip_prefix('\u{feff}').unwrap_or(&request.text);
    with_parsed(&request.file, text, |file| {
        if file.panicked || !file.errors.is_empty() {
            return HashMap::new();
        }
        let view = View::of(file.program, file.halves);
        let measured = request.measures.iter().map(|measure| {
            let found = match measure {
                Measure::AssertionHelpers => assertions::evidence(&view),
                Measure::BlankLines => blank_lines(file, &view),
                Measure::JsxBrackets => jsx::brackets(&view, text),
                Measure::JsxQuotes => jsx::quotes(&view, text),
                Measure::RouteAuth => super::route_auth::evidence::evidence(&view),
                Measure::TableReads => table_reads::evidence(&view),
            };
            (*measure, found)
        });
        measured.collect()
    })
}

fn answer(line: &str) -> String {
    let request: Request =
        serde_json::from_str(line).unwrap_or_else(|problem| args::fail(&format!("{COMMAND}: bad request: {problem}")));
    let found = crate::engine::guard::file(COMMAND, &request.file, || evidence(&request)).unwrap_or_default();
    serde_json::to_string(&found).expect("text")
}

pub fn run(rest: &[String]) {
    let mut arguments = Args::new(COMMAND, rest);
    let (mut requests, mut out) = (None, None);
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--requests" => requests = Some(arguments.value("--requests")),
            "--out" => out = Some(arguments.value("--out")),
            other => arguments.unknown(other),
        }
    }
    let lines = args::lines(&arguments.required(requests, "--requests"));
    let answers: Vec<String> = lines.par_iter().map(|line| answer(line)).collect();
    args::emit(out.as_deref(), &answers.join("\n"));
}
