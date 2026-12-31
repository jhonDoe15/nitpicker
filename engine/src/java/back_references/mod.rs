mod queries;
mod source;
mod uses;

#[cfg(test)]
mod tests;

use std::collections::HashSet;
use std::path::Path;

use rayon::prelude::*;
use serde_json::json;

use source::{Model, Relation, Source};

const OWNING: [&str; 2] = ["ManyToOne", "OneToOne"];

/// A line of the request list: `source\t<path>` names a file of the entity model, in Node's order, and
/// `finding\t<line>\t<path>` asks whether the relation on that line is a back reference.
struct Request {
    sources: Vec<String>,
    findings: Vec<(usize, String)>,
}

fn request(lines: &[String]) -> Option<Request> {
    let mut request = Request {
        sources: Vec::new(),
        findings: Vec::new(),
    };
    for line in lines {
        match line.split_once('\t')? {
            ("source", file) => request.sources.push(file.to_owned()),
            ("finding", rest) => {
                let (number, file) = rest.split_once('\t')?;
                request.findings.push((number.parse().ok()?, file.to_owned()));
            }
            _ => return None,
        }
    }
    Some(request)
}

fn snake_case(name: &str) -> String {
    let mut snake = String::with_capacity(name.len());
    let mut before = ' ';
    for character in name.chars() {
        if character.is_ascii_uppercase() && (before.is_ascii_lowercase() || before.is_ascii_digit()) {
            snake.push('_');
        }
        snake.push(character);
        before = character;
    }
    snake
}

fn is_back_reference(model: &Model, relation: &Relation) -> Option<bool> {
    if !OWNING.contains(&relation.annotation.as_str()) || relation.mapped_by().is_some() {
        return Some(false);
    }
    if !model.is_only_inverse(relation) || model.is_subclassed_or_inherits(&relation.owner) {
        return Some(false);
    }
    let declaring = &model.sources.iter().find(|source| source.file == relation.file)?.text;
    if source::is_renamed(declaring) {
        return Some(false);
    }
    let table = source::table_name(declaring).unwrap_or_else(|| snake_case(&relation.owner));
    let target = queries::Target {
        entity: &relation.owner,
        field: &relation.field,
        table: &table,
    };
    queries::reads_only_filtered(model, &target)
}

/// The indices of the findings that sit on a back reference, or nothing where Node has to judge them.
fn dropped(request: &Request) -> Option<Vec<usize>> {
    let sources: Vec<Source> = request
        .sources
        .par_iter()
        .map(|file| source::read(Path::new(file), file))
        .collect::<Option<_>>()?;
    let model = Model::of(sources)?;
    let asked: HashSet<usize> = (0..request.findings.len()).collect();
    let judged: Vec<(usize, bool)> = asked
        .into_par_iter()
        .map(|index| {
            let (line, file) = &request.findings[index];
            let relation = model
                .relations
                .iter()
                .find(|found| found.file == *file && found.first <= *line && *line <= found.last);
            match relation {
                Some(relation) => Some((index, is_back_reference(&model, relation)?)),
                None => Some((index, false)),
            }
        })
        .collect::<Option<_>>()?;
    let mut dropped: Vec<usize> = judged
        .into_iter()
        .filter(|(_, back)| *back)
        .map(|(index, _)| index)
        .collect();
    dropped.sort_unstable();
    Some(dropped)
}

pub fn run(args: &[String]) {
    let mut arguments = crate::cli::Args::new("java-back-references", args);
    let (mut list, mut out) = (None, None);
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--request" => list = Some(arguments.value("--request")),
            "--out" => out = Some(arguments.value("--out")),
            _ => arguments.unknown(&argument),
        }
    }
    let lines = crate::cli::args::lines(&arguments.required(list, "--request"));
    let out = arguments.required(out, "--out");
    let answer = request(&lines).and_then(|request| dropped(&request));
    let answer = answer.map_or_else(|| json!({}), |dropped| json!({ "dropped": dropped }));
    crate::cli::args::write(&out, &answer.to_string());
}
