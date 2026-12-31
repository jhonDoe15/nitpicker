//! `java-sources --in <request> --out <file>`: the selected sources as JSON, `[file, module]` pairs.
use crate::cli::args;
use std::io::Write;

const COMMAND: &str = "java-sources";

pub fn run(rest: &[String]) {
    let (input, out) = crate::cli::in_and_out(COMMAND, rest);
    let request: super::Request = args::json(COMMAND, &args::read(&input));
    let selected = super::select(&request).unwrap_or_else(|problem| args::fail(&problem));
    let mut sink = args::sink(Some(&out));
    serde_json::to_writer(&mut sink, &selected)
        .map_err(std::io::Error::from)
        .and_then(|()| sink.flush())
        .unwrap_or_else(|problem| args::fail(&format!("cannot write: {problem}")));
}
