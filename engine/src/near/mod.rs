pub(crate) mod canonical;
pub(crate) mod keys;
pub(crate) mod search;
pub mod text;
pub(crate) mod tree;
pub mod units;

use rayon::prelude::*;
use serde::Deserialize;
use std::io::Write;

#[derive(Deserialize)]
struct Header {
    lists: Vec<Vec<Vec<usize>>>,
}

fn arguments(args: &[String]) -> (String, String) {
    let mut arguments = crate::cli::Args::new("near-duplicate-search", args);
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

fn input_problem(problem: impl std::fmt::Display) -> ! {
    crate::cli::fail(&format!("near-duplicate input: {problem}"))
}

fn write_prepared(sink: &mut impl Write, prepared: &search::Prepared) -> std::io::Result<()> {
    if !prepared.large() {
        return writeln!(sink, "{{\"size\":{}}}", prepared.size);
    }
    let key = serde_json::to_string(&prepared.plain_key).expect("json");
    let (size, rewritten, tree) = (prepared.size, prepared.rewritten, &prepared.tree);
    writeln!(
        sink,
        "{{\"size\":{size},\"rewritten\":{rewritten},\"plainKey\":{key},\"tree\":{tree}}}"
    )
}

pub fn near_duplicate_search(args: &[String]) {
    let (input, out) = arguments(args);
    let text = crate::cli::args::read(&input);
    let mut lines = text.lines();
    let header: Header = serde_json::from_str(lines.next().unwrap_or_else(|| input_problem("no header line")))
        .unwrap_or_else(|problem| input_problem(problem));
    let trees: Vec<&str> = lines.collect();
    let prepared: Result<Vec<search::Prepared>, serde_json::Error> = trees
        .par_iter()
        .map(|line| search::parse_tree(line).map(search::prepare))
        .collect();
    let mut prepared = prepared.unwrap_or_else(|problem| input_problem(problem));
    let units = search::searchables(&mut prepared);
    let mut sink = crate::cli::args::sink(Some(&out));
    for unit in &prepared {
        write_prepared(&mut sink, unit).expect("write");
    }
    for choices in &header.lists {
        let (members, pairs) = search::list_pairs(choices, &units);
        let pairs: Vec<[usize; 2]> = pairs.into_iter().map(|(first, second)| [first, second]).collect();
        writeln!(sink, "{}", serde_json::json!({ "members": members, "pairs": pairs })).expect("write");
    }
    sink.flush().expect("write");
}
