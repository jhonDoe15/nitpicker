//! `project-files --root <folder> --out <file> [--skip <name>]...`: the listing as JSON.
use crate::cli::args::{self, Args};
use std::io::Write;
use std::path::Path;

const COMMAND: &str = "project-files";

pub fn run(rest: &[String]) {
    let mut arguments = Args::new(COMMAND, rest);
    let (mut root, mut out, mut skipped) = (None, None, Vec::new());
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--root" => root = Some(arguments.value("--root")),
            "--out" => out = Some(arguments.value("--out")),
            "--skip" => skipped.push(arguments.value("--skip")),
            other => arguments.unknown(other),
        }
    }
    let root = arguments.required(root, "--root");
    let out = arguments.required(out, "--out");
    let skipped: Vec<&str> = skipped.iter().map(String::as_str).collect();
    let files = super::files(Path::new(&root), &skipped).unwrap_or_else(|problem| args::fail(&problem));
    let mut sink = args::sink(Some(&out));
    serde_json::to_writer(&mut sink, &files)
        .map_err(std::io::Error::from)
        .and_then(|()| sink.flush())
        .unwrap_or_else(|problem| args::fail(&format!("cannot write: {problem}")));
}
