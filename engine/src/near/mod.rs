pub(crate) mod canonical;
pub(crate) mod findings;
pub(crate) mod inline;
pub(crate) mod judge;
pub(crate) mod kept;
pub(crate) mod keys;
pub(crate) mod report;
pub(crate) mod search;
pub mod text;
pub(crate) mod tree;
pub mod units;
pub(crate) mod walk;

use rayon::prelude::*;
use serde::Deserialize;
use std::io::Write;

#[derive(Deserialize)]
struct Header {
    lists: Vec<Vec<Vec<usize>>>,
}

fn input_problem(problem: impl std::fmt::Display) -> ! {
    crate::cli::fail(&format!("near-duplicate input: {problem}"))
}

pub fn near_duplicate_search(args: &[String]) {
    let (input, out) = crate::cli::in_and_out("near-duplicate-search", args);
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
    let found: Vec<search::Listed> = header
        .lists
        .iter()
        .map(|choices| search::list_pairs(choices, &units))
        .collect();
    drop(units);
    let tree = |at: usize| search::parse_tree(trees[at]).expect("parsed before");
    let (read, found) = judge::copies(&prepared, &header.lists, found, &tree);
    let answers: Vec<String> = (prepared.par_iter().zip(read).enumerate())
        .map(|(at, (unit, is_read))| {
            let read = (is_read && unit.large()).then(|| tree(at));
            read.map_or_else(|| format!("\"size\":{}", unit.size), search::answer)
        })
        .collect();
    for answer in answers {
        writeln!(sink, "{{{answer}}}").expect("write");
    }
    for (members, pairs) in found {
        let pairs: Vec<[usize; 2]> = pairs.into_iter().map(|(first, second)| [first, second]).collect();
        writeln!(sink, "{}", serde_json::json!({ "members": members, "pairs": pairs })).expect("write");
    }
    sink.flush().expect("write");
}
