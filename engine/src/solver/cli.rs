//! `logic-decide`: answers `shared/logic` questions with the engine solver, one JSON line in, one out.
use super::questions::{options_of, term_of};
use super::{counterexample, decide, Counterexample};
use crate::near::text::{json_text, mapped_surrogates};
use crate::typescript::rules::logic_terms::Term;
use rayon::prelude::*;
use serde::Deserialize;
use serde_json::Value;
use std::io::Write;

fn arguments(args: &[String]) -> (String, String) {
    let mut arguments = crate::cli::Args::new("logic-decide", args);
    let (mut input, mut out) = (None, None);
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--in" => input = Some(arguments.value("--in")),
            "--out" => out = Some(arguments.value("--out")),
            other => arguments.unknown(other),
        }
    }
    (arguments.required(input, "--in"), arguments.required(out, "--out"))
}

/// The question on one line, however deeply its terms nest; `None` when a text in it cannot be read exactly.
fn question(line: &str) -> Result<Option<Value>, serde_json::Error> {
    let Some(line) = mapped_surrogates(line) else {
        return Ok(None);
    };
    let mut input = serde_json::Deserializer::from_str(&line);
    input.disable_recursion_limit();
    let row = Value::deserialize(&mut input)?;
    input.end()?;
    Ok(Some(row))
}

fn answer(row: &Value) -> String {
    let conditions: Vec<Term> =
        row["conditions"].as_array().map(|all| all.iter().map(term_of).collect()).unwrap_or_default();
    let (query, options) = (term_of(&row["query"]), options_of(row));
    if row["explain"] != Value::Bool(true) {
        return decide(&conditions, &query, options).name().to_string();
    }
    match counterexample(&conditions, &query, options) {
        Counterexample::Found(values) => values,
        Counterexample::Impossible => "none".to_string(),
        Counterexample::Unsettled => "open".to_string(),
    }
}

/// Each non-empty input line is `{"conditions":[Term..],"query":Term,"options":{..}}`; the answer to line N is
/// output line N: `{"result":"true"|"false"|"open"|"unreachable"}`. With `"explain":true` the result is
/// a counterexample as `counterexample` of `shared/logic/decide.mts` writes it, `none` when the engine proves there
/// is none, and `open` when it cannot tell. A text of a question may hold half a surrogate pair, as `JSON.stringify`
/// writes it, and an answer that shows it writes it the same way. `resourceLimit` is Z3's and is ignored.
pub fn run(args: &[String]) {
    let (input, out) = arguments(args);
    let text = crate::cli::args::read(&input);
    let mut rows = Vec::new();
    for line in text.lines().filter(|line| !line.trim().is_empty()) {
        match question(line) {
            Ok(row) => rows.push(row),
            Err(problem) => crate::cli::fail(&format!("logic-decide input: {problem}")),
        }
    }
    let answers: Vec<String> = rows.par_iter().map(|row| row.as_ref().map_or_else(|| "open".to_string(), answer)).collect();
    let mut sink = crate::cli::args::sink(Some(&out));
    for answer in answers {
        let mut text = String::new();
        json_text(&mut text, Some(answer.as_str()));
        writeln!(sink, "{{\"result\":{text}}}").expect("write");
    }
    sink.flush().expect("write");
}
